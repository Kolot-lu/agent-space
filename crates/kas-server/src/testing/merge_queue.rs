//! In-memory merge queue for UI harnesses.

use kas_app::{CommandService, Deps, MailboxService};
use std::sync::Arc;

/// In-memory merge queue bound to `review` for UI harnesses.
#[must_use]
pub fn test_merge_queue(
    deps: &Deps,
    commands: Arc<CommandService>,
    mailbox: Arc<MailboxService>,
    review: &Arc<kas_app::ReviewService>,
) -> (
    Arc<kas_app::MergeQueueService>,
    Arc<kas_app::testing::FakeMergeQueueRepo>,
) {
    let entries = Arc::new(kas_app::testing::FakeMergeQueueRepo::new());
    let repo: Arc<dyn kas_app::MergeQueueRepo> = entries.clone();
    let queue = kas_app::MergeQueueService::new(deps.clone(), repo, commands, mailbox);
    review.bind_merge_queue(Arc::clone(&queue));
    queue.bind_review(Arc::clone(review));
    (queue, entries)
}
