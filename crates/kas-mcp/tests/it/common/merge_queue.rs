//! In-memory merge queue for MCP fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{
    CommandService, Deps, MailboxService, MergeQueueRepo, MergeQueueService, ReviewService,
};
use std::sync::Arc;

pub(crate) fn bind_merge_queue(
    deps: &Deps,
    commands: &Arc<CommandService>,
    mailbox: &Arc<MailboxService>,
    review: &Arc<ReviewService>,
) -> (
    Arc<MergeQueueService>,
    Arc<kas_app::testing::FakeMergeQueueRepo>,
) {
    let entries = Arc::new(kas_app::testing::FakeMergeQueueRepo::new());
    let queue = MergeQueueService::new(
        deps.clone(),
        Arc::clone(&entries) as Arc<dyn MergeQueueRepo>,
        Arc::clone(commands),
        Arc::clone(mailbox),
    );
    queue.bind_review(Arc::clone(review));
    review.bind_merge_queue(Arc::clone(&queue));
    (queue, entries)
}
