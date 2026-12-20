//! Pending `(project, path)` jobs for background summary refresh.

use super::lock;
use kas_domain::ProjectId;
use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;
use tokio::sync::Notify;

/// Oldest pending jobs are dropped once this many are waiting.
const PENDING_CAP: usize = 256;

struct Pending {
    order: VecDeque<(ProjectId, String)>,
    seen: HashSet<(ProjectId, String)>,
}

/// Deduplicating FIFO of summary refresh requests.
pub(crate) struct SummaryQueue {
    pending: Mutex<Pending>,
    notify: Notify,
}

impl SummaryQueue {
    /// Empty queue.
    pub(crate) fn new() -> Self {
        Self {
            pending: Mutex::new(Pending {
                order: VecDeque::new(),
                seen: HashSet::new(),
            }),
            notify: Notify::new(),
        }
    }

    /// Enqueues `path` of `project` unless that pair is already waiting.
    pub(crate) fn request(&self, project: ProjectId, path: &str) {
        let key = (project, path.to_owned());
        {
            let mut pending = lock(&self.pending);
            if !pending.seen.insert(key.clone()) {
                return;
            }
            if pending.order.len() >= PENDING_CAP
                && let Some(dropped) = pending.order.pop_front()
            {
                pending.seen.remove(&dropped);
                tracing::debug!(
                    project = %dropped.0,
                    path = %dropped.1,
                    "summary queue full; dropped oldest"
                );
            }
            pending.order.push_back(key);
        }
        self.notify.notify_one();
    }

    /// Next waiting job, or `None` when the queue is empty.
    pub(crate) fn next(&self) -> Option<(ProjectId, String)> {
        let mut pending = lock(&self.pending);
        let job = pending.order.pop_front()?;
        pending.seen.remove(&job);
        Some(job)
    }

    /// Completes when a new request is enqueued.
    pub(crate) fn notified(&self) -> tokio::sync::futures::Notified<'_> {
        self.notify.notified()
    }

    /// Waiting jobs, oldest first. Tests inspect this without draining.
    #[cfg(feature = "testing")]
    pub(crate) fn pending(&self) -> Vec<(ProjectId, String)> {
        lock(&self.pending).order.iter().cloned().collect()
    }
}
