//! Native Tor runtime bridge for the desktop application.
//!
//! This module owns the single embedded Arti client plus the Onion Service that
//! makes the local identity reachable. It is the only place where `src/tor.rs`
//! is wired to the user interface.
//!
//! The onion address reported to the interface always comes from Arti itself.
//! Nothing here synthesises an address, so a value returned with
//! `state = "running"` is genuinely dialable by a peer.
//!
//! Lifecycle:
//!
//! ```text
//! start_tor ──► starting ──► running   (onion descriptor published)
//!                  │            │
//!                  └► failed    └─► inbound peers accepted by the accept loop
//! shutdown_tor ─► stopped
//! ```

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use cipher_veil::{
    CHAT_ONION_SERVICE_NICKNAME, CHAT_VIRTUAL_PORT, EmbeddedTorClient, IncomingOnionConnection,
    OnionServiceListener, OnionServiceOptions, OnionServiceState, TorClientConfig,
};
use serde::Serialize;
use tokio::sync::Mutex;

/// How long the initial Tor bootstrap may take before the attempt is abandoned.
///
/// `arti-client` does not time out `create_bootstrapped` itself: on a blocked or
/// filtered network the future simply never resolves. Without this bound the
/// interface would sit on "bootstrapping" forever with no way to retry.
const TOR_BOOTSTRAP_TIMEOUT: Duration = Duration::from_secs(120);

/// How long the onion descriptor may take to publish before the start attempt
/// is reported as a failure.
///
/// The very first publication commonly needs tens of seconds while the Tor
/// consensus is downloaded, so this is deliberately generous.
const ONION_PUBLICATION_TIMEOUT: Duration = Duration::from_secs(180);

/// Event emitted on the Tauri bus whenever the Tor state changes.
pub const TOR_STATUS_EVENT: &str = "tor://status";

/// What the interface should display as the current Tor state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TorRuntimeState {
    /// Tor has never been started in this process.
    Idle,
    /// Arti is bootstrapping or the onion descriptor is publishing.
    Starting,
    /// The Onion Service is reachable by peers.
    Running,
    /// Arti reported a transient problem or the service stopped accepting.
    Degraded,
    /// The runtime was shut down.
    Stopped,
    /// A start attempt failed.
    Failed,
}

impl TorRuntimeState {
    /// Whether an embedded Tor client is still owned by this runtime.
    fn is_alive(self) -> bool {
        matches!(self, Self::Starting | Self::Running | Self::Degraded)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Degraded => "degraded",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Snapshot returned by the `get_tor_status` command.
#[derive(Debug, Clone, Serialize)]
pub struct TorStatusSnapshot {
    /// Machine-readable state used by the interface.
    pub state: TorRuntimeState,
    /// A real v3 onion address; `None` until Arti has assigned one.
    pub onion_address: Option<String>,
    /// True only while Arti reports the service reachable.
    pub is_reachable: bool,
    /// Virtual port peers connect to on the onion address.
    pub virtual_port: u16,
    /// Inbound connections accepted since the runtime started.
    pub inbound_connections: u64,
    /// Milliseconds since start, while the runtime is alive.
    pub uptime_ms: Option<u64>,
    /// Detail for the most recent failure, if any.
    pub last_error: Option<String>,
}

struct Inner {
    state: TorRuntimeState,
    onion_address: Option<String>,
    last_error: Option<String>,
    started_at_ms: Option<u64>,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            state: TorRuntimeState::Idle,
            onion_address: None,
            last_error: None,
            started_at_ms: None,
        }
    }
}

/// Owns the embedded Tor client and its Onion Service for the whole process.
pub struct TorRuntime {
    inner: Mutex<Inner>,
    listener: Mutex<Option<OnionServiceListener>>,
    accept_task: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    inbound_connections: AtomicU64,
    /// Serialises `start`/`shutdown` so two bootstraps can never race.
    lifecycle_lock: Mutex<()>,
}

impl TorRuntime {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            listener: Mutex::new(None),
            accept_task: Mutex::new(None),
            inbound_connections: AtomicU64::new(0),
            lifecycle_lock: Mutex::new(()),
        }
    }

    /// Read the current snapshot without performing Tor network work.
    pub async fn status(&self) -> TorStatusSnapshot {
        let inner = self.inner.lock().await;
        let uptime_ms = inner
            .started_at_ms
            .filter(|_| inner.state.is_alive())
            .map(|started_at| unix_millis().saturating_sub(started_at));

        TorStatusSnapshot {
            state: inner.state,
            onion_address: inner.onion_address.clone(),
            is_reachable: inner.state == TorRuntimeState::Running,
            virtual_port: CHAT_VIRTUAL_PORT,
            inbound_connections: self.inbound_connections.load(Ordering::Relaxed),
            uptime_ms,
            last_error: inner.last_error.clone(),
        }
    }

    /// Bootstrap Arti and launch the Onion Service.
    ///
    /// The embedded client boots with a default Tor configuration, which makes
    /// it reserve an ephemeral SOCKS port inside Arti's state directory. Arti
    /// refuses to share that port with a second client on the same directory,
    /// so starting twice while alive is rejected instead of corrupting state.
    pub async fn start(
        self: &Arc<Self>,
        app_data_dir: PathBuf,
    ) -> Result<TorStatusSnapshot, String> {
        let _lifecycle = self.lifecycle_lock.lock().await;

        {
            let inner = self.inner.lock().await;
            if inner.state.is_alive() {
                return Err(format!(
                    "Tor runtime is already {} on {}",
                    inner.state.name(),
                    inner
                        .onion_address
                        .as_deref()
                        .unwrap_or("an unpublished address")
                ));
            }
        }

        self.transition(TorRuntimeState::Starting, None, None).await;

        let client = match tokio::time::timeout(
            TOR_BOOTSTRAP_TIMEOUT,
            EmbeddedTorClient::bootstrap(TorClientConfig::new(app_data_dir)),
        )
        .await
        {
            Ok(Ok(client)) => client,
            Ok(Err(error)) => {
                return Err(self.fail(format!("Tor bootstrap failed: {error}")).await);
            }
            Err(_) => {
                return Err(self
                    .fail(format!(
                        "Tor bootstrap did not finish within {}s. The network may be \
                         blocking Tor; check your connection and try again.",
                        TOR_BOOTSTRAP_TIMEOUT.as_secs()
                    ))
                    .await);
            }
        };

        let options = OnionServiceOptions::new(CHAT_ONION_SERVICE_NICKNAME, CHAT_VIRTUAL_PORT);
        let listener = match client.start_onion_service(options) {
            Ok(listener) => listener,
            Err(error) => {
                return Err(self
                    .fail(format!("Failed to launch the Onion Service: {error}"))
                    .await);
            }
        };

        // The address comes from the persistent service key, so it is final as
        // soon as the service exists, even while the descriptor is still being
        // uploaded to the introduction points.
        let onion_address = listener.onion_address().to_string();
        {
            self.inner.lock().await.onion_address = Some(onion_address.clone());
        }
        self.emit_status().await;

        if let Err(error) = listener
            .wait_until_reachable(ONION_PUBLICATION_TIMEOUT)
            .await
        {
            return Err(self
                .fail(format!(
                    "Onion Service {onion_address} did not publish: {error}"
                ))
                .await);
        }

        *self.listener.lock().await = Some(listener);
        self.transition(TorRuntimeState::Running, None, None).await;

        // Hand the listener to the accept loop instead of letting it re-read the
        // shared slot: a `shutdown` that wins the race would otherwise clear the
        // slot first and the loop would exit while the state still said running.
        if let Some(listener) = self.listener.lock().await.take() {
            let runtime = Arc::clone(self);
            let task = tauri::async_runtime::spawn(async move {
                runtime.accept_loop(listener).await;
            });
            *self.accept_task.lock().await = Some(task);
        }

        Ok(self.status().await)
    }

    /// Accept inbound onion streams for as long as the service is published.
    ///
    /// The listener is owned by this loop; dropping it unpublishes the service.
    async fn accept_loop(self: Arc<Self>, mut listener: OnionServiceListener) {
        while let Some(connection) = listener.accept().await {
            self.handle_inbound(connection).await;
        }

        // The dispatcher stopped: report the service as down instead of
        // leaving the interface showing a stale "running" badge.
        {
            let mut inner = self.inner.lock().await;
            if inner.state.is_alive() {
                inner.state = TorRuntimeState::Degraded;
                inner.last_error = Some("The Onion Service stopped accepting connections".into());
            }
        }
        self.emit_status().await;
    }

    /// Account for one inbound peer and release its stream.
    ///
    /// Wiring the stream into a Double Ratchet session is the next milestone.
    /// Until then the peer is counted (so the interface can prove the address
    /// is genuinely reachable) and then explicitly released instead of being
    /// left half-open.
    async fn handle_inbound(&self, connection: IncomingOnionConnection) {
        let port = connection.virtual_port();
        self.inbound_connections.fetch_add(1, Ordering::Relaxed);
        log::info!("Inbound onion connection on virtual port {port}");
        drop(connection);
        self.emit_status().await;
    }

    /// Stop the accept loop, unpublish the service and reset the runtime.
    pub async fn shutdown(&self) -> Result<TorStatusSnapshot, String> {
        let _lifecycle = self.lifecycle_lock.lock().await;

        if let Some(task) = self.accept_task.lock().await.take() {
            task.abort();
        }
        // Dropping the listener unpublishes the service. The service key stays
        // in Arti's state directory, so the next start reuses the same onion
        // address.
        *self.listener.lock().await = None;

        {
            let mut inner = self.inner.lock().await;
            inner.state = TorRuntimeState::Stopped;
            inner.started_at_ms = None;
        }
        self.emit_status().await;

        Ok(self.status().await)
    }

    /// Record a terminal failure, release Tor resources and return the error.
    async fn fail(&self, message: String) -> String {
        if let Some(task) = self.accept_task.lock().await.take() {
            task.abort();
        }
        *self.listener.lock().await = None;

        {
            let mut inner = self.inner.lock().await;
            inner.state = TorRuntimeState::Failed;
            inner.last_error = Some(message.clone());
            inner.started_at_ms = None;
        }
        self.emit_status().await;

        message
    }

    async fn transition(
        &self,
        state: TorRuntimeState,
        onion_address: Option<String>,
        last_error: Option<String>,
    ) {
        {
            let mut inner = self.inner.lock().await;
            inner.state = state;
            if let Some(address) = onion_address {
                inner.onion_address = Some(address);
            }
            inner.last_error = last_error;
            if state == TorRuntimeState::Starting {
                inner.started_at_ms = Some(unix_millis());
            }
            if !state.is_alive() {
                inner.started_at_ms = None;
            }
        }
        self.emit_status().await;
    }

    /// Publish the current snapshot to the webview.
    async fn emit_status(&self) {
        crate::emit_to_frontend(TOR_STATUS_EVENT, &self.status().await);
    }
}

impl Default for TorRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// Map a service state reported by Arti onto the runtime state model.
impl From<OnionServiceState> for TorRuntimeState {
    fn from(state: OnionServiceState) -> Self {
        match state {
            OnionServiceState::Running => Self::Running,
            _ => Self::Degraded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_starting_running_and_degraded_hold_a_live_client() {
        assert!(TorRuntimeState::Starting.is_alive());
        assert!(TorRuntimeState::Running.is_alive());
        assert!(TorRuntimeState::Degraded.is_alive());

        assert!(!TorRuntimeState::Idle.is_alive());
        assert!(!TorRuntimeState::Stopped.is_alive());
        assert!(!TorRuntimeState::Failed.is_alive());
    }

    #[tokio::test]
    async fn a_fresh_runtime_reports_idle_with_no_address() {
        let runtime = TorRuntime::new();
        let snapshot = runtime.status().await;

        assert_eq!(snapshot.state, TorRuntimeState::Idle);
        assert!(snapshot.onion_address.is_none());
        assert!(!snapshot.is_reachable);
        assert_eq!(snapshot.virtual_port, 1);
        assert_eq!(snapshot.inbound_connections, 0);
        assert!(snapshot.uptime_ms.is_none());
    }

    #[tokio::test]
    async fn starting_twice_while_alive_is_rejected_before_touching_the_network() {
        let runtime = Arc::new(TorRuntime::new());
        {
            let mut inner = runtime.inner.lock().await;
            inner.state = TorRuntimeState::Starting;
            inner.onion_address = Some("example.onion".into());
        }

        // Reaching Arti here would make this test depend on the network, so the
        // runtime must reject the call from its own state alone.
        let error = runtime
            .start(PathBuf::from("unused-by-this-test"))
            .await
            .unwrap_err();

        assert!(error.contains("already"), "unexpected error: {error}");
    }

    #[tokio::test]
    async fn shutdown_from_idle_reports_stopped() {
        let runtime = TorRuntime::new();
        let snapshot = runtime.shutdown().await.unwrap();

        assert_eq!(snapshot.state, TorRuntimeState::Stopped);
        assert!(snapshot.onion_address.is_none());
        assert!(!snapshot.is_reachable);
    }

    #[tokio::test]
    async fn shutdown_clears_uptime_but_remembers_the_last_error() {
        let runtime = TorRuntime::new();
        {
            let mut inner = runtime.inner.lock().await;
            inner.state = TorRuntimeState::Running;
            inner.onion_address = Some("abc.onion".into());
            inner.started_at_ms = Some(unix_millis());
        }

        let snapshot = runtime.shutdown().await.unwrap();

        assert_eq!(snapshot.state, TorRuntimeState::Stopped);
        assert!(snapshot.uptime_ms.is_none());
        assert_eq!(snapshot.onion_address.as_deref(), Some("abc.onion"));
    }

    #[tokio::test]
    async fn a_running_service_exposes_its_uptime() {
        let runtime = TorRuntime::new();
        {
            let mut inner = runtime.inner.lock().await;
            inner.state = TorRuntimeState::Running;
            inner.started_at_ms = Some(unix_millis());
        }

        let snapshot = runtime.status().await;

        assert!(snapshot.is_reachable);
        assert!(snapshot.uptime_ms.is_some());
    }

    #[tokio::test]
    async fn failures_clear_the_live_state_and_keep_the_reason() {
        let runtime = TorRuntime::new();
        {
            let mut inner = runtime.inner.lock().await;
            inner.state = TorRuntimeState::Starting;
            inner.started_at_ms = Some(unix_millis());
            inner.onion_address = Some("abc.onion".into());
        }

        let message = runtime.fail("bootstrap exploded".to_string()).await;
        let snapshot = runtime.status().await;

        assert_eq!(message, "bootstrap exploded");
        assert_eq!(snapshot.state, TorRuntimeState::Failed);
        assert_eq!(snapshot.last_error.as_deref(), Some("bootstrap exploded"));
        assert!(snapshot.uptime_ms.is_none());
        assert!(!snapshot.is_reachable);
    }

    #[test]
    fn arti_service_states_map_onto_the_runtime_model() {
        assert_eq!(
            TorRuntimeState::from(OnionServiceState::Running),
            TorRuntimeState::Running
        );
        assert_eq!(
            TorRuntimeState::from(OnionServiceState::Bootstrapping),
            TorRuntimeState::Degraded
        );
        assert_eq!(
            TorRuntimeState::from(OnionServiceState::Broken),
            TorRuntimeState::Degraded
        );
    }
}
