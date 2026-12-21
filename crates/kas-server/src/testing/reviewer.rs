//! In-memory reviewer service for UI harnesses.

use kas_app::ports::{FeedRepo, ReviewRepo};
use kas_app::testing::{FakeReviewRepo, InMemoryFeedRepo};
use kas_app::{AutonomyService, Deps, MailboxService, ReviewerService};
use std::sync::Arc;

/// In-memory [`ReviewerService`] for UI harnesses.
#[must_use]
pub fn test_reviewer_service(
    deps: &Deps,
    mailbox: Arc<MailboxService>,
    autonomy: Arc<AutonomyService>,
) -> Arc<ReviewerService> {
    ReviewerService::new(
        deps.clone(),
        Arc::new(FakeReviewRepo::new()) as Arc<dyn ReviewRepo>,
        Arc::new(InMemoryFeedRepo::new()) as Arc<dyn FeedRepo>,
        mailbox,
        autonomy,
    )
}
