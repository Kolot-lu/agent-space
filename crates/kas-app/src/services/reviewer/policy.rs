//! Reviewer policy passthrough and crash requeue.

use super::service::ReviewerService;
use crate::AppResult;
use kas_domain::{ProjectId, ReviewState};

impl ReviewerService {
    /// Requeues Running records after a daemon restart, then pumps every project.
    pub async fn recover_after_crash(&self) -> AppResult<()> {
        let projects = self.deps.projects.list().await?;
        for project in projects {
            if let Some(mut record) = self.reviews.running(project.id()).await? {
                record.requeue()?;
                self.reviews.save(&record).await?;
                self.publish(project.id(), record.task());
            }
            if let Err(err) = self.pump(project.id()).await {
                tracing::warn!(project = %project.id(), %err, "reviewer pump after crash failed");
            }
        }
        Ok(())
    }

    /// Requeues a Running review owned by `agent` after a crash.
    pub async fn on_reviewer_failed(&self, agent: kas_domain::AgentId) -> AppResult<()> {
        let Some(loaded) = self.deps.agents.get(agent).await? else {
            return Ok(());
        };
        let Some(mut record) = self.reviews.running(loaded.project_id()).await? else {
            return Ok(());
        };
        if !matches!(record.state(), ReviewState::Running { reviewer } if *reviewer == agent) {
            return Ok(());
        }
        record.requeue()?;
        self.reviews.save(&record).await?;
        self.publish(record.project(), record.task());
        self.pump(record.project()).await
    }

    /// Reads the stored reviewer policy.
    pub async fn get_policy(&self, project: ProjectId) -> AppResult<kas_domain::ReviewerPolicy> {
        Ok(self.autonomy.get(project).await?.policy.reviewer().clone())
    }

    /// Replaces the stored reviewer policy, keeping other autonomy fields.
    pub async fn set_policy(
        &self,
        project: ProjectId,
        reviewer: kas_domain::ReviewerPolicy,
    ) -> AppResult<()> {
        let snapshot = self.autonomy.get(project).await?;
        let policy = snapshot.policy.with_reviewer(reviewer);
        self.autonomy.set_policy(project, policy).await
    }
}
