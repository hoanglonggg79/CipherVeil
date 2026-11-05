//! Background task for automatic disappearing message purging.

use std::{sync::Arc, time::Duration};
use tokio::{sync::Mutex, task::JoinHandle, time::sleep};

use crate::Database;

/// A background worker that periodically purges expired messages from the database.
pub struct DisappearingMessagesWorker {
    task: JoinHandle<()>,
}

impl DisappearingMessagesWorker {
    /// Spawn a background worker to periodically purge expired messages.
    pub fn spawn(database: Arc<Mutex<Database>>, interval: Duration) -> Self {
        let task = tokio::spawn(async move {
            loop {
                sleep(interval).await;
                let db = database.lock().await;
                let _ = db.purge_expired_messages();
            }
        });

        Self { task }
    }

    /// Stop the background worker and wait for its task to terminate.
    pub async fn shutdown(mut self) {
        self.task.abort();
        let _ = (&mut self.task).await;
    }
}

impl Drop for DisappearingMessagesWorker {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IdentityKeypair;
    use rusqlite::params;

    #[tokio::test]
    async fn background_worker_purges_expired_messages() {
        let database = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();

        let msg_id = {
            let db = database.lock().await;
            let contact_id = db
                .add_contact(
                    "Alice",
                    &alice.signing_public_key().to_bytes(),
                    &alice.encryption_public_key(),
                    None,
                )
                .unwrap();
            let conversation_id = db.get_or_create_conversation(contact_id, Some(1)).unwrap();
            let msg_id = db
                .insert_message(
                    conversation_id,
                    &bob.signing_public_key().to_bytes(),
                    b"background purge target",
                    &[0u8; 24],
                )
                .unwrap();

            // Set message to already expired
            db.connection()
                .execute(
                    "UPDATE messages SET expires_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-5 seconds') WHERE id = ?1",
                    params![msg_id],
                )
                .unwrap();

            msg_id
        };

        // Spawn worker checking every 20ms
        let worker =
            DisappearingMessagesWorker::spawn(Arc::clone(&database), Duration::from_millis(20));

        // Sleep 100ms to allow worker to run at least one purge cycle
        tokio::time::sleep(Duration::from_millis(100)).await;

        {
            let db = database.lock().await;
            let count: i64 = db
                .connection()
                .query_row(
                    "SELECT COUNT(*) FROM messages WHERE id = ?1",
                    params![msg_id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(
                count, 0,
                "message should have been purged by background worker"
            );
        }

        worker.shutdown().await;
    }
}
