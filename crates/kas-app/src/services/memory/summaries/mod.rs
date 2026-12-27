//! Lazy module summaries: queue, bottom-up builder and the agent summarizer.

mod agent_summarizer;
mod ask;
mod build;
mod input;
mod queue;
mod refused;
mod reply;

pub use agent_summarizer::AgentSummarizer;
pub(crate) use queue::SummaryQueue;
pub(crate) use refused::Refusals;
pub(super) use reply::addresses_a_person;

use super::MemoryService;
use kas_domain::ProjectId;

pub(super) use crate::services::lock;
pub(super) use build::Walk;

impl MemoryService {
    /// Enqueues a background refresh of `path` (`""` is the project overview).
    pub fn request_summary(&self, project: ProjectId, path: &str) {
        self.summaries_queue.request(project, path);
    }

    /// Next queued summary job, or `None` when nothing is waiting.
    #[must_use]
    pub fn take_summary_job(&self) -> Option<(ProjectId, String)> {
        self.summaries_queue.next()
    }

    /// Completes when a summary job is enqueued.
    pub async fn wait_summary_job(&self) {
        self.summaries_queue.notified().await;
    }

    /// Waiting summary jobs, oldest first.
    #[cfg(feature = "testing")]
    #[must_use]
    pub fn pending_summaries(&self) -> Vec<(ProjectId, String)> {
        self.summaries_queue.pending()
    }
}
