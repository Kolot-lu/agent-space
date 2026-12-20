//! Persist a stop or resume and notify feed, coordinator and the UI.

use super::service::AutonomyService;
use crate::services::coordinator_note::note_coordinator;
use crate::{AppEvent, AppResult};
use kas_domain::{AutonomyPolicy, AutonomyState, AutonomyStopReason, FeedKind, ProjectId};

impl AutonomyService {
    pub(super) async fn persist(
        &self,
        project: ProjectId,
        policy: &AutonomyPolicy,
        state: &AutonomyState,
    ) -> AppResult<()> {
        self.repo.save(project, policy, state).await
    }

    pub(super) async fn apply_stop(
        &self,
        project: ProjectId,
        reason: AutonomyStopReason,
    ) -> AppResult<bool> {
        let (policy, state) = self.load(project).await?;
        if state.is_stopped() {
            return Ok(false);
        }
        let at = self.deps.clock.now();
        let stopped = state.stop(reason.clone(), at);
        self.persist(project, &policy, &stopped).await?;
        let text = format!("autonomy stopped: {}", reason.describe());
        self.append_feed(project, &text).await?;
        self.deps.bus.publish(AppEvent::AutonomyChanged { project });
        let note = format!(
            "autonomy stopped: {}; ask the user before starting new work",
            reason.describe()
        );
        note_coordinator(
            self.deps.agents.as_ref(),
            self.deliverer.as_ref(),
            project,
            note,
            "autonomy",
        )
        .await;
        Ok(true)
    }

    pub(super) async fn apply_resume(&self, project: ProjectId) -> AppResult<()> {
        let (policy, _) = self.load(project).await?;
        let at = self.deps.clock.now();
        let running = AutonomyState::running(at);
        self.persist(project, &policy, &running).await?;
        self.reset_project(project);
        self.snapshot_baseline(project).await?;
        self.append_feed(project, "autonomy resumed").await?;
        self.deps.bus.publish(AppEvent::AutonomyChanged { project });
        Ok(())
    }

    async fn append_feed(&self, project: ProjectId, text: &str) -> AppResult<()> {
        crate::services::feed::append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            project,
            FeedKind::Autonomy,
            None,
            text,
            true,
        )
        .await?;
        Ok(())
    }
}
