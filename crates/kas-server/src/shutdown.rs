//! Process lifecycle for the UI WebSocket surface: the graceful shutdown signal, the connected UI
//! clients, and whether the daemon stays up without them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::sync::Notify;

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
}

/// Counts one connected UI client until dropped.
#[derive(Debug)]
pub(crate) struct ClientGuard {
    inner: Arc<Inner>,
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.inner.clients.fetch_sub(1, Ordering::SeqCst);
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

    /// Counts an authenticated UI client while the guard lives. A local (token) client means the
    /// app is back, so it clears the keep-running choice.
    pub(crate) fn client_connected(&self, local: bool) -> ClientGuard {
        if local {
            self.set_keep_running(false);
        }
        self.inner.clients.fetch_add(1, Ordering::SeqCst);
        ClientGuard {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Connected UI clients (local apps and paired devices).
    #[must_use]
    pub fn clients(&self) -> usize {
        self.inner.clients.load(Ordering::SeqCst)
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
    fn clients_are_counted_and_a_local_client_clears_keep_running() {
        let handle = ShutdownHandle::new();
        handle.set_keep_running(true);
        let device = handle.client_connected(false);
        assert_eq!(handle.clients(), 1);
        assert!(
            handle.keep_running(),
            "a paired device does not clear the choice"
        );
        let local = handle.client_connected(true);
        assert_eq!(handle.clients(), 2);
        assert!(!handle.keep_running());
        drop(device);
        drop(local);
        assert_eq!(handle.clients(), 0);
    }

    #[tokio::test]
    async fn wait_resolves_when_already_requested() {
        let handle = ShutdownHandle::new();
        handle.request();
        handle.wait().await;
    }
}
