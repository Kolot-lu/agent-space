//! Crate-internal access for services that build on changesets (onboarding).

use super::service::{ChangesetService, ChangesetTargets};
use crate::AppResult;
use crate::services::feed::append_feed_line;
use kas_domain::{FeedKind, ProjectId};

impl ChangesetService {
    /// Owning services a changeset item can mutate.
    pub(crate) fn targets(&self) -> &ChangesetTargets {
        &self.targets
    }

    /// Appends one status line from the daemon to the project feed.
    pub(crate) async fn post_status(&self, project: ProjectId, text: &str) -> AppResult<()> {
        append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            project,
            FeedKind::Status,
            None,
            text,
            true,
        )
        .await
        .map(|_| ())
    }
}
