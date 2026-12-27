//! One running job per key: callers that arrive while it runs share its result.

use super::lock;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

type Running<V> = Arc<Mutex<HashMap<String, broadcast::Sender<V>>>>;

/// Shares one running job per key among concurrent callers.
///
/// Nothing is cached: the first call after a job ends starts a new one.
#[derive(Debug)]
pub struct SingleFlight<V> {
    running: Running<V>,
}

impl<V> Clone for SingleFlight<V> {
    fn clone(&self) -> Self {
        Self {
            running: Arc::clone(&self.running),
        }
    }
}

impl<V> Default for SingleFlight<V> {
    fn default() -> Self {
        Self {
            running: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl<V: Clone + Send + 'static> SingleFlight<V> {
    /// Returns the result of the job running for `key`, starting `work` when there is none.
    ///
    /// The job runs in its own task, so a caller that goes away does not stop it for the
    /// others. `None` when the job stopped without a result.
    pub async fn run<F, Fut>(&self, key: String, work: F) -> Option<V>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = V> + Send + 'static,
    {
        let mut receiver = {
            let mut running = lock(&self.running);
            if let Some(sender) = running.get(&key) {
                sender.subscribe()
            } else {
                let (sender, receiver) = broadcast::channel(1);
                running.insert(key.clone(), sender.clone());
                drop(running);
                let slot = Slot {
                    running: Arc::clone(&self.running),
                    key,
                };
                let work = work();
                tokio::spawn(async move {
                    let value = work.await;
                    // Free the key first: nobody may subscribe after the result is sent.
                    drop(slot);
                    let _ = sender.send(value);
                });
                receiver
            }
        };
        receiver.recv().await.ok()
    }
}

/// Frees the key when dropped, also when the job panics.
struct Slot<V> {
    running: Running<V>,
    key: String,
}

impl<V> Drop for Slot<V> {
    fn drop(&mut self) {
        lock(&self.running).remove(&self.key);
    }
}
