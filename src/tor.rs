//! Embedded Tor transport and v3 Onion Service listener.
//!
//! This module owns the Arti client used by CipherVeil.  It intentionally does
//! not expose a raw TCP listener: outbound connections are created by Arti and
//! inbound connections arrive through an Arti Onion Service.  Keeping those
//! two paths in one type makes it difficult for a caller to accidentally add a
//! direct-IP fallback later.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use arti_client::{DataStream, TorClient as ArtiTorClient};
use futures_util::{Stream, StreamExt};
use safelog::DisplayRedacted;
use thiserror::Error;
use tokio::{sync::mpsc, task::JoinHandle, time::timeout};
use tor_cell::relaycell::msg::{Connected, End, EndReason};
use tor_hscrypto::pk::HsId;
use tor_hsservice::{
    OnionServiceConfig, RendRequest, RunningOnionService, status::State as ArtiOnionServiceState,
};
use tor_persist::hsnickname::HsNickname;
use tor_proto::stream::IncomingStreamRequest;
use tor_rtcompat::PreferredRuntime;

const DEFAULT_INTRO_POINTS: u8 = 3;
const DEFAULT_MAX_STREAMS_PER_CIRCUIT: u32 = 64;
const DEFAULT_CONNECTION_QUEUE_CAPACITY: usize = 64;
const MAX_MAX_STREAMS_PER_CIRCUIT: u32 = 1024;
const MAX_CONNECTION_QUEUE_CAPACITY: usize = 1024;
const QUEUE_RESERVATION_TIMEOUT: Duration = Duration::from_secs(5);

/// The high-level state of a running Onion Service.
///
/// Arti continues to retry transient introduction-point and descriptor
/// publication failures. Callers should treat [`Self::Broken`] as a
/// diagnostic state rather than assuming that publication has permanently
/// failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OnionServiceState {
    /// The service has not started or has stopped.
    Shutdown,
    /// Arti is establishing introduction points or publishing its descriptor.
    Bootstrapping,
    /// The service is reachable, but with fewer introduction points than requested.
    DegradedReachable,
    /// The service has introduction points but its descriptor is not fully published.
    DegradedUnreachable,
    /// The service is fully reachable according to Arti.
    Running,
    /// Arti is retrying after a transient failure.
    Recovering,
    /// Arti has reported a service failure.
    Broken,
    /// Arti reported a state not known by this wrapper version.
    Unknown,
}

impl OnionServiceState {
    /// Return whether Arti currently believes that clients can reach the service.
    pub fn is_reachable(self) -> bool {
        matches!(self, Self::Running | Self::DegradedReachable)
    }
}

impl From<ArtiOnionServiceState> for OnionServiceState {
    fn from(state: ArtiOnionServiceState) -> Self {
        match state {
            ArtiOnionServiceState::Shutdown => Self::Shutdown,
            ArtiOnionServiceState::Bootstrapping => Self::Bootstrapping,
            ArtiOnionServiceState::DegradedReachable => Self::DegradedReachable,
            ArtiOnionServiceState::DegradedUnreachable => Self::DegradedUnreachable,
            ArtiOnionServiceState::Running => Self::Running,
            ArtiOnionServiceState::Recovering => Self::Recovering,
            ArtiOnionServiceState::Broken => Self::Broken,
            _ => Self::Unknown,
        }
    }
}

/// A stream carried entirely through the embedded Tor client.
pub type TorStream = DataStream;

/// Errors returned by the embedded Tor transport.
#[derive(Debug, Error)]
pub enum TorError {
    #[error("Arti operation failed: {0}")]
    Arti(#[from] arti_client::Error),
    #[error("Tor configuration failed: {0}")]
    Configuration(String),
    #[error("the Tor state and cache directories must be non-empty and different")]
    InvalidDirectories,
    #[error("the target must be a valid v3 onion address")]
    InvalidOnionAddress,
    #[error("the Tor port must be between 1 and 65535")]
    InvalidPort,
    #[error("the Onion Service nickname is invalid")]
    InvalidServiceNickname,
    #[error("the Onion Service connection queue capacity must be greater than zero")]
    InvalidQueueCapacity,
    #[error(
        "the Onion Service connection queue capacity must not exceed {MAX_CONNECTION_QUEUE_CAPACITY}"
    )]
    QueueCapacityTooLarge,
    #[error("the maximum streams per circuit must be between 1 and {MAX_MAX_STREAMS_PER_CIRCUIT}")]
    InvalidMaxStreamsPerCircuit,
    #[error("the embedded Tor runtime requires a running Tokio runtime")]
    RuntimeRequired,
    #[error("Arti did not return an address for the launched Onion Service")]
    OnionAddressUnavailable,
    #[error("the Onion Service was disabled by configuration")]
    OnionServiceDisabled,
    #[error("the Onion Service did not become reachable before the deadline")]
    OnionServiceReadinessTimeout,
    #[error("the Onion Service stopped before becoming reachable")]
    OnionServiceStopped,
}

/// Filesystem locations used by Arti.
///
/// The state directory contains Arti's persistent directory state and Onion
/// Service keys.  The cache directory contains downloaded directory data.
/// Both directories must be private to the application.  Arti applies its own
/// filesystem permission checks when it opens them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorClientConfig {
    state_dir: PathBuf,
    cache_dir: PathBuf,
}

impl TorClientConfig {
    /// Create Arti state and cache directories below an application directory.
    pub fn new(application_directory: impl Into<PathBuf>) -> Self {
        let application_directory = application_directory.into();
        Self {
            state_dir: application_directory.join("tor-state"),
            cache_dir: application_directory.join("tor-cache"),
        }
    }

    /// Create a configuration with explicit Arti state and cache directories.
    pub fn from_directories(state_dir: impl Into<PathBuf>, cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            state_dir: state_dir.into(),
            cache_dir: cache_dir.into(),
        }
    }

    /// Return the directory where Arti stores persistent state and service keys.
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    /// Return the directory where Arti stores its directory cache.
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    fn validate(&self) -> Result<(), TorError> {
        if self.state_dir.as_os_str().is_empty()
            || self.cache_dir.as_os_str().is_empty()
            || self.state_dir == self.cache_dir
        {
            return Err(TorError::InvalidDirectories);
        }
        Ok(())
    }
}

/// Options for one persistent v3 Onion Service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnionServiceOptions {
    nickname: String,
    virtual_port: u16,
    intro_points: u8,
    max_streams_per_circuit: u32,
    connection_queue_capacity: usize,
}

impl OnionServiceOptions {
    /// Create an Onion Service that accepts `virtual_port` connections.
    ///
    /// `nickname` is a local Arti identifier, not the public onion address.
    /// The public address is generated from the persistent service key and is
    /// available from [`OnionServiceListener::onion_address`].
    pub fn new(nickname: impl Into<String>, virtual_port: u16) -> Self {
        Self {
            nickname: nickname.into(),
            virtual_port,
            intro_points: DEFAULT_INTRO_POINTS,
            max_streams_per_circuit: DEFAULT_MAX_STREAMS_PER_CIRCUIT,
            connection_queue_capacity: DEFAULT_CONNECTION_QUEUE_CAPACITY,
        }
    }

    /// Change the number of introduction points Arti publishes.
    pub fn with_intro_points(mut self, intro_points: u8) -> Self {
        self.intro_points = intro_points;
        self
    }

    /// Change the maximum number of streams permitted on one rendezvous circuit.
    pub fn with_max_streams_per_circuit(mut self, maximum: u32) -> Self {
        self.max_streams_per_circuit = maximum;
        self
    }

    /// Change the bounded queue used to hand accepted streams to the caller.
    pub fn with_connection_queue_capacity(mut self, capacity: usize) -> Self {
        self.connection_queue_capacity = capacity;
        self
    }

    /// Return the configured virtual port.
    pub fn virtual_port(&self) -> u16 {
        self.virtual_port
    }

    fn validate(&self) -> Result<(), TorError> {
        if self.virtual_port == 0 {
            return Err(TorError::InvalidPort);
        }
        if self.intro_points < DEFAULT_INTRO_POINTS || self.intro_points > 20 {
            return Err(TorError::Configuration(
                "the Onion Service must use between 3 and 20 introduction points".into(),
            ));
        }
        if self.max_streams_per_circuit == 0
            || self.max_streams_per_circuit > MAX_MAX_STREAMS_PER_CIRCUIT
        {
            return Err(TorError::InvalidMaxStreamsPerCircuit);
        }
        if self.connection_queue_capacity == 0 {
            return Err(TorError::InvalidQueueCapacity);
        }
        if self.connection_queue_capacity > MAX_CONNECTION_QUEUE_CAPACITY {
            return Err(TorError::QueueCapacityTooLarge);
        }
        Ok(())
    }

    fn build_arti_config(&self) -> Result<OnionServiceConfig, TorError> {
        let nickname =
            HsNickname::new(self.nickname.clone()).map_err(|_| TorError::InvalidServiceNickname)?;
        let mut builder = OnionServiceConfig::builder();
        builder.nickname(nickname);
        builder.enabled(true);
        builder.num_intro_points(self.intro_points);
        builder.max_concurrent_streams_per_circuit(self.max_streams_per_circuit);
        builder
            .build()
            .map_err(|error| TorError::Configuration(error.to_string()))
    }
}

/// A running embedded Arti client.
pub struct EmbeddedTorClient {
    client: Arc<ArtiTorClient<PreferredRuntime>>,
    config: TorClientConfig,
}

impl EmbeddedTorClient {
    /// Bootstrap a new embedded Tor client.
    ///
    /// This performs network I/O and must be called from a Tokio runtime.  No
    /// external Tor process or SOCKS proxy is used.
    pub async fn bootstrap(config: TorClientConfig) -> Result<Self, TorError> {
        // Arti's PreferredRuntime::current() panics when no Tokio runtime is
        // active. Keep that implementation detail out of this public API and
        // return the same recoverable error used by the listener path.
        if tokio::runtime::Handle::try_current().is_err() {
            return Err(TorError::RuntimeRequired);
        }
        config.validate()?;
        std::fs::create_dir_all(config.state_dir())
            .map_err(|error| TorError::Configuration(error.to_string()))?;
        std::fs::create_dir_all(config.cache_dir())
            .map_err(|error| TorError::Configuration(error.to_string()))?;

        let arti_config = arti_client::config::TorClientConfigBuilder::from_directories(
            config.state_dir(),
            config.cache_dir(),
        )
        .build()
        .map_err(|error| TorError::Configuration(error.to_string()))?;
        let client = ArtiTorClient::<PreferredRuntime>::create_bootstrapped(arti_config).await?;

        Ok(Self { client, config })
    }

    /// Return the Arti configuration locations used by this client.
    pub fn config(&self) -> &TorClientConfig {
        &self.config
    }

    /// Connect to a v3 Onion Service through Tor.
    ///
    /// The address is parsed as an `HsId` before it is handed to Arti.  This
    /// prevents callers from using an IP address or a clearnet hostname on
    /// this application transport path.
    pub async fn connect(
        &self,
        onion_address: &str,
        virtual_port: u16,
    ) -> Result<TorStream, TorError> {
        if virtual_port == 0 {
            return Err(TorError::InvalidPort);
        }
        let onion_address: HsId = onion_address
            .parse()
            .map_err(|_| TorError::InvalidOnionAddress)?;
        let onion_address = onion_address.display_unredacted().to_string();
        Ok(self.client.connect((onion_address, virtual_port)).await?)
    }

    /// Launch a v3 Onion Service and return its inbound stream listener.
    ///
    /// Dropping the returned listener stops publishing the service and aborts
    /// its request-dispatch task.  The service identity remains in Arti's
    /// state directory, so a later launch with the same nickname keeps the
    /// same onion address.
    pub fn start_onion_service(
        &self,
        options: OnionServiceOptions,
    ) -> Result<OnionServiceListener, TorError> {
        options.validate()?;
        let service_config = options.build_arti_config()?;
        let runtime =
            tokio::runtime::Handle::try_current().map_err(|_| TorError::RuntimeRequired)?;
        let Some((service, rend_requests)) = self.client.launch_onion_service(service_config)?
        else {
            return Err(TorError::OnionServiceDisabled);
        };
        let onion_address = service
            .onion_address()
            .ok_or(TorError::OnionAddressUnavailable)?
            .display_unredacted()
            .to_string();
        let (sender, receiver) = mpsc::channel(options.connection_queue_capacity);
        let virtual_port = options.virtual_port;
        let task = runtime.spawn(dispatch_onion_requests(rend_requests, sender, virtual_port));

        Ok(OnionServiceListener {
            onion_address,
            virtual_port,
            receiver,
            _client: Arc::clone(&self.client),
            _service: service,
            task,
        })
    }
}

/// One inbound stream accepted by an [`OnionServiceListener`].
pub struct IncomingOnionConnection {
    stream: TorStream,
    virtual_port: u16,
}

impl IncomingOnionConnection {
    /// Return the virtual port used by the remote client.
    pub fn virtual_port(&self) -> u16 {
        self.virtual_port
    }

    /// Borrow the underlying Tor stream.
    pub fn stream(&self) -> &TorStream {
        &self.stream
    }

    /// Mutably borrow the underlying Tor stream.
    pub fn stream_mut(&mut self) -> &mut TorStream {
        &mut self.stream
    }

    /// Consume the connection and return its Tor stream.
    pub fn into_stream(self) -> TorStream {
        self.stream
    }
}

/// A bounded inbound listener for one v3 Onion Service.
pub struct OnionServiceListener {
    onion_address: String,
    virtual_port: u16,
    receiver: mpsc::Receiver<IncomingOnionConnection>,
    // Keep the embedded Tor client alive for as long as the service listener
    // exists; callers may otherwise drop their client handle prematurely.
    _client: Arc<ArtiTorClient<PreferredRuntime>>,
    // Keeping this handle alive keeps the service published.  The request
    // task is aborted explicitly in Drop so no task can outlive its listener.
    _service: Arc<RunningOnionService>,
    task: JoinHandle<()>,
}

impl OnionServiceListener {
    /// Return the public v3 onion address, including the `.onion` suffix.
    pub fn onion_address(&self) -> &str {
        &self.onion_address
    }

    /// Return the only virtual port accepted by this listener.
    pub fn virtual_port(&self) -> u16 {
        self.virtual_port
    }

    /// Return Arti's current high-level publication and reachability state.
    pub fn status(&self) -> OnionServiceState {
        self._service.status().state().into()
    }

    /// Return whether Arti currently believes the service is reachable.
    pub fn is_reachable(&self) -> bool {
        self.status().is_reachable()
    }

    /// Wait until Arti reports that the service is reachable.
    ///
    /// The service address is available as soon as the identity key is loaded,
    /// but descriptor publication is asynchronous. This method prevents a
    /// caller from treating an allocated address as proof that the service is
    /// already reachable. Transient `Broken` and `Recovering` states are
    /// observed while Arti retries publication. The caller controls the
    /// deadline so a network outage cannot block shutdown indefinitely.
    pub async fn wait_until_reachable(&self, deadline: Duration) -> Result<(), TorError> {
        let wait = async {
            let mut status_events = self._service.status_events();
            let mut first_event = true;

            while let Some(status) = status_events.next().await {
                let state: OnionServiceState = status.state().into();
                if state.is_reachable() {
                    return Ok(());
                }
                if !first_event && matches!(state, OnionServiceState::Shutdown) {
                    return Err(TorError::OnionServiceStopped);
                }
                first_event = false;
            }

            Err(TorError::OnionServiceStopped)
        };

        timeout(deadline, wait)
            .await
            .map_err(|_| TorError::OnionServiceReadinessTimeout)?
    }

    /// Wait for the next accepted Onion Service stream.
    ///
    /// `None` means that the dispatcher stopped or the listener was closed.
    pub async fn accept(&mut self) -> Option<IncomingOnionConnection> {
        self.receiver.recv().await
    }
}

impl Drop for OnionServiceListener {
    fn drop(&mut self) {
        self.receiver.close();
        self.task.abort();
    }
}

impl OnionServiceListener {
    /// Stop the dispatcher and wait for its task to finish before dropping the
    /// Arti service handle.
    pub async fn shutdown(mut self) {
        self.receiver.close();
        self.task.abort();
        let _ = (&mut self.task).await;
    }
}

async fn dispatch_onion_requests<S>(
    rend_requests: S,
    sender: mpsc::Sender<IncomingOnionConnection>,
    virtual_port: u16,
) where
    S: Stream<Item = RendRequest> + Send + 'static,
{
    let mut rend_requests = Box::pin(rend_requests);
    while let Some(rend_request) = rend_requests.as_mut().next().await {
        let Ok(mut stream_requests) = rend_request.accept().await else {
            continue;
        };

        while let Some(stream_request) = stream_requests.next().await {
            let requested_port = match stream_request.request() {
                IncomingStreamRequest::Begin(begin) => begin.port(),
                _ => {
                    let _ = stream_request.reject(End::new_misc()).await;
                    continue;
                }
            };

            if requested_port != virtual_port {
                let _ = stream_request.reject(End::new_misc()).await;
                continue;
            }

            // Reserve the bounded queue slot before accepting the Tor stream.
            // If the application is not consuming connections, this keeps a
            // pending request from becoming an established stream that holds a
            // rendezvous circuit indefinitely. A timeout turns sustained
            // overload into an explicit RESOURCELIMIT rejection.
            let permit = match timeout(QUEUE_RESERVATION_TIMEOUT, sender.reserve()).await {
                Ok(Ok(permit)) => permit,
                Ok(Err(_)) => return,
                Err(_) => {
                    let _ = stream_request
                        .reject(End::new_with_reason(EndReason::RESOURCELIMIT))
                        .await;
                    continue;
                }
            };

            let Ok(stream) = stream_request.accept(Connected::new_empty()).await else {
                continue;
            };
            permit.send(IncomingOnionConnection {
                stream,
                virtual_port: requested_port,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_directory_is_split_into_private_state_and_cache() {
        let config = TorClientConfig::new("cipherveil");
        assert_eq!(config.state_dir(), Path::new("cipherveil/tor-state"));
        assert_eq!(config.cache_dir(), Path::new("cipherveil/tor-cache"));
    }

    #[test]
    fn invalid_directory_layout_is_rejected_before_bootstrap() {
        let config = TorClientConfig::from_directories("", "cache");
        assert!(matches!(
            config.validate(),
            Err(TorError::InvalidDirectories)
        ));

        let config = TorClientConfig::from_directories("same", "same");
        assert!(matches!(
            config.validate(),
            Err(TorError::InvalidDirectories)
        ));
    }

    #[test]
    fn onion_service_options_validate_ports_and_queue_capacity() {
        assert!(matches!(
            OnionServiceOptions::new("cipherveil", 0).validate(),
            Err(TorError::InvalidPort)
        ));
        assert!(matches!(
            OnionServiceOptions::new("cipherveil", 9000)
                .with_connection_queue_capacity(0)
                .validate(),
            Err(TorError::InvalidQueueCapacity)
        ));
        assert!(matches!(
            OnionServiceOptions::new("cipherveil", 9000)
                .with_connection_queue_capacity(MAX_CONNECTION_QUEUE_CAPACITY + 1)
                .validate(),
            Err(TorError::QueueCapacityTooLarge)
        ));
        assert!(matches!(
            OnionServiceOptions::new("cipherveil", 9000)
                .with_max_streams_per_circuit(MAX_MAX_STREAMS_PER_CIRCUIT + 1)
                .validate(),
            Err(TorError::InvalidMaxStreamsPerCircuit)
        ));
        assert!(
            OnionServiceOptions::new("cipherveil", 9000)
                .with_intro_points(2)
                .validate()
                .is_err()
        );
        assert!(
            OnionServiceOptions::new("cipherveil", 9000)
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn onion_service_nickname_is_validated_without_starting_tor() {
        let options = OnionServiceOptions::new("not a valid nickname", 9000);
        assert!(matches!(
            options.build_arti_config(),
            Err(TorError::InvalidServiceNickname)
        ));
    }

    #[test]
    fn only_v3_onion_addresses_are_accepted_by_the_parser() {
        let valid = HsId::from([0u8; 32]).display_unredacted().to_string();
        assert!(valid.parse::<HsId>().is_ok());
        assert!("example.com".parse::<HsId>().is_err());
        assert!("127.0.0.1".parse::<HsId>().is_err());
    }

    #[test]
    fn bootstrap_returns_runtime_error_instead_of_panicking() {
        use std::{future::Future, task::Context};

        let config = TorClientConfig::new("cipherveil-test");
        let mut bootstrap = Box::pin(EmbeddedTorClient::bootstrap(config));
        let result = bootstrap.as_mut().poll(&mut Context::from_waker(
            futures_util::task::noop_waker_ref(),
        ));

        assert!(matches!(
            result,
            std::task::Poll::Ready(Err(TorError::RuntimeRequired))
        ));
    }

    #[tokio::test]
    async fn dispatcher_handles_a_closed_request_stream_without_leaking() {
        let (sender, mut receiver) = mpsc::channel(1);
        dispatch_onion_requests(futures_util::stream::empty(), sender, 9000).await;
        assert!(receiver.recv().await.is_none());
    }

    #[tokio::test]
    async fn a_full_handoff_queue_applies_bounded_backpressure() {
        let (sender, mut receiver) = mpsc::channel::<()>(1);
        sender.send(()).await.unwrap();

        assert!(
            timeout(Duration::from_millis(20), sender.reserve())
                .await
                .is_err()
        );
        receiver.close();
    }
}
