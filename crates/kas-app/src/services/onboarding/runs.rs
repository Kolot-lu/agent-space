//! Last run, automatic run after project creation and the note for a new coordinator.

use super::note::{NoteFacts, coordinator_note};
use super::service::{Onboarding, OnboardingService};
use crate::AppResult;
use crate::ports::OnboardingRun;
use crate::services::lookup::load_project;
use kas_domain::{ChangeAuthor, ProjectId};
use std::sync::Arc;

impl OnboardingService {
    /// When onboarding last ran for `project`, or `None` when it never ran.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn last_run(&self, project: ProjectId) -> AppResult<Option<OnboardingRun>> {
        load_project(&self.deps, project).await?;
        self.onboarding.latest(project).await
    }

    /// Starts [`Self::run_after_create`] in the background; project creation never waits for it.
    pub fn start_after_create(self: &Arc<Self>, project: ProjectId) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let _ = this.run_after_create(project).await;
        });
    }

    /// Onboards a project that was just created. A project without repositories is skipped.
    /// A failure is logged and posted to the project feed; it never reaches the caller.
    pub async fn run_after_create(&self, project: ProjectId) -> Option<Onboarding> {
        let loaded = match load_project(&self.deps, project).await {
            Ok(loaded) => loaded,
            Err(err) => {
                tracing::warn!(%project, %err, "automatic onboarding: project not loaded");
                return None;
            }
        };
        if loaded.repos().is_empty() {
            return None;
        }
        match self.onboard(project, ChangeAuthor::System).await {
            Ok(run) => Some(run),
            Err(err) => {
                tracing::warn!(%project, %err, "automatic onboarding failed");
                let text = format!(
                    "automatic onboarding failed: {}. Start it again from the project settings.",
                    crate::services::changeset::one_line_error(&err)
                );
                if let Err(feed_err) = self.changesets.post_status(project, &text).await {
                    tracing::warn!(%project, %feed_err, "automatic onboarding feed note failed");
                }
                None
            }
        }
    }

    /// The note of the latest run, rebuilt from storage, for a coordinator that starts after it.
    ///
    /// `None` when onboarding never ran or the stored run cannot be read.
    pub async fn latest_note(&self, project: ProjectId) -> Option<String> {
        let loaded = load_project(&self.deps, project).await.ok()?;
        let run = self.onboarding.latest(project).await.ok()??;
        let sheet = self.changesets.get(project, run.changeset).await.ok()?;
        let findings = self.onboarding.get(run.changeset).await.ok()??;
        Some(coordinator_note(&NoteFacts::from_stored(
            &loaded, &sheet, &findings,
        )))
    }
}
