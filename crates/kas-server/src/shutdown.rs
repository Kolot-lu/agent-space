//! Process lifecycle for the UI WebSocket surface: the graceful shutdown signal, the connected UI
//! clients, and whether the daemon stays up without them.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use tokio::time::Instant;

/// Cloneable handle that asks the daemon process to stop accepting connections. It also counts
/// connected UI clients and holds the "keep running without an app" choice, which the idle exit
/// of an app-started daemon reads.
#[derive(Clone, Debug)]
pub struct ShutdownHandle {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    requested: AtomicBool,
    notify: Notify,
    clients: AtomicUsize,
    keep_running: AtomicBool,
    /// When a UI client last connected or disconnected.
    last_client: Mutex<Option<Instant>>,
}

impl Inner {
    fn touch(&self) {
        if let Ok(mut last) = self.last_client.lock() {
            *last = Some(Instant::now());
        }
    }
}

/// Counts one connected UI client until dropped.
#[derive(Debug)]
pub(crate) struct ClientGuard {
    inner: Arc<Inner>,
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.inner.clients.fetch_sub(1, Ordering::SeqCst);
        self.inner.touch();
    }
}

impl ShutdownHandle {
    /// Creates a handle that has not been requested yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                requested: AtomicBool::new(false),
                notify: Notify::new(),
                clients: AtomicUsize::new(0),
                keep_running: AtomicBool::new(false),
                last_client: Mutex::new(None),
            }),
        }
    }

    /// Marks shutdown as requested and wakes waiters.
    pub fn request(&self) {
        self.inner.requested.store(true, Ordering::SeqCst);
        self.inner.notify.notify_waiters();
    }

    /// Whether [`Self::request`] has already been called.
    #[must_use]
    pub fn is_requested(&self) -> bool {
        self.inner.requested.load(Ordering::SeqCst)
    }

    /// Counts an authenticated UI client while the guard lives. The app coming back clears the
    /// keep-running choice; a CLI command or a paired device does not.
    pub(crate) fn client_connected(&self, app: bool) -> ClientGuard {
        if app {
            self.set_keep_running(false);
        }
        self.inner.clients.fetch_add(1, Ordering::SeqCst);
        self.inner.touch();
        ClientGuard {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Connected UI clients (local apps and paired devices).
    #[must_use]
    pub fn clients(&self) -> usize {
        self.inner.clients.load(Ordering::SeqCst)
    }

    /// When a UI client last connected or disconnected; `None` before the first one. The idle
    /// exit counts from here, so a visit between two of its checks still resets the timer.
    #[must_use]
    pub fn last_client_activity(&self) -> Option<Instant> {
        self.inner.last_client.lock().ok().and_then(|last| *last)
    }

    /// Records whether the daemon stays up while no app is connected.
    pub fn set_keep_running(&self, keep: bool) {
        self.inner.keep_running.store(keep, Ordering::SeqCst);
    }

    /// Whether the user asked to keep the daemon running without an app.
    #[must_use]
    pub fn keep_running(&self) -> bool {
        self.inner.keep_running.load(Ordering::SeqCst)
    }

    /// Resolves once [`Self::request`] has been called (including if it already was).
    pub async fn wait(&self) {
        loop {
            if self.is_requested() {
                return;
            }
            self.inner.notify.notified().await;
        }
    }
}

impl Default for ShutdownHandle {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn wait_resolves_after_request() {
        let handle = ShutdownHandle::new();
        let waiter = handle.clone();
        let task = tokio::spawn(async move {
            waiter.wait().await;
        });
        handle.request();
        task.await.expect("join");
        assert!(handle.is_requested());
    }

    #[test]
    fn clients_are_counted_and_only_the_app_clears_keep_running() {
        let handle = ShutdownHandle::new();
        handle.set_keep_running(true);
        let device = handle.client_connected(false);
        assert_eq!(handle.clients(), 1);
        assert!(
            handle.keep_running(),
            "a paired device does not clear the choice"
        );
        let cli = handle.client_connected(false);
        assert!(handle.keep_running(), "a CLI command does not clear it");
        let local = handle.client_connected(true);
        assert_eq!(handle.clients(), 3);
        assert!(!handle.keep_running());
        drop(device);
        drop(cli);
        drop(local);
        assert_eq!(handle.clients(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn connect_and_disconnect_both_record_the_last_activity() {
        let handle = ShutdownHandle::new();
        assert_eq!(handle.last_client_activity(), None);
        let guard = handle.client_connected(false);
        let connected = handle.last_client_activity().expect("connect recorded");
        tokio::time::advance(std::time::Duration::from_secs(5)).await;
        drop(guard);
        let left = handle.last_client_activity().expect("disconnect recorded");
        assert_eq!(left - connected, std::time::Duration::from_secs(5));
    }

    #[tokio::test]
    async fn wait_resolves_when_already_requested() {
        let handle = ShutdownHandle::new();
        handle.request();
        handle.wait().await;
    }
}
