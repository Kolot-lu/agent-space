//! Process-wide graceful shutdown signal for the UI WebSocket surface.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

/// Cloneable handle that asks the daemon process to stop accepting connections.
#[derive(Clone, Debug)]
pub struct ShutdownHandle {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    requested: AtomicBool,
    notify: Notify,
}

impl ShutdownHandle {
    /// Creates a handle that has not been requested yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                requested: AtomicBool::new(false),
                notify: Notify::new(),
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

    #[tokio::test]
    async fn wait_resolves_when_already_requested() {
        let handle = ShutdownHandle::new();
        handle.request();
        handle.wait().await;
    }
}
