//! Reuse or spawn the project's reviewer agent.

use super::REVIEWER_ROLE;
use super::service::ReviewerService;
use crate::AppResult;
use crate::services::feed::append_feed_line;
use kas_domain::{
    Agent, AgentKind, AgentName, AgentStatus, FeedKind, ModelChoice, PermissionMode, ProjectId,
    RoleName, suggest_reviewer,
};

impl ReviewerService {
    pub(super) async fn ensure_reviewer(
        &self,
        project: ProjectId,
        author: kas_domain::AgentId,
    ) -> AppResult<Option<Agent>> {
        let agents = self.agents()?;
        let listed = agents.list(project).await?;
        if let Some(existing) = listed.iter().find(|agent| {
            agent.role().as_str() == REVIEWER_ROLE && agent.kind() == AgentKind::Worker
        }) {
            if matches!(existing.status(), AgentStatus::Idle | AgentStatus::Asleep) {
                return Ok(Some(existing.clone()));
            }
            if matches!(existing.status(), AgentStatus::Stopped) {
                return Ok(Some(agents.restart(existing.id()).await?));
            }
            return Ok(None);
        }
        let Some(choice) = self.model_choice(project, author).await? else {
            return Ok(None);
        };
        if self
            .usage()?
            .ensure_spawn_allowed(project, RoleName::new(REVIEWER_ROLE)?, None)
            .await
            .is_err()
        {
            append_feed_line(
                &self.deps,
                self.feed.as_ref(),
                project,
                FeedKind::Status,
                None,
                "Reviewer spawn refused by budget; review stays queued.",
                true,
            )
            .await?;
            return Ok(None);
        }
        agents
            .spawn(
                project,
                AgentName::new("reviewer")?,
                RoleName::new(REVIEWER_ROLE)?,
                AgentKind::Worker,
                choice,
                PermissionMode::Manual,
            )
            .await
            .map(Some)
    }

    async fn model_choice(
        &self,
        project: ProjectId,
        author: kas_domain::AgentId,
    ) -> AppResult<Option<ModelChoice>> {
        let policy = self.autonomy.get(project).await?.policy;
        if let Some(choice) = policy.reviewer().choice() {
            return Ok(Some(choice.clone()));
        }
        let author_agent = crate::services::lookup::not_found(
            "agent",
            author.to_string(),
            self.deps.agents.get(author).await?,
        )?;
        let available = self.available_choices().await;
        Ok(suggest_reviewer(&author_agent.model().provider, &available)
            .or_else(|| Some(author_agent.model().clone())))
    }

    async fn available_choices(&self) -> Vec<ModelChoice> {
        let Some(catalog) = crate::services::lock(&self.catalog).clone() else {
            return Vec::new();
        };
        let mut choices = Vec::new();
        for provider in self.deps.connector.providers() {
            if let Ok(Some(view)) = catalog.catalog_if_ready(&provider.id).await {
                for model in view.models {
                    choices.push(ModelChoice {
                        provider: provider.id.clone(),
                        model: model.id,
                        reasoning_effort: None,
                    });
                }
            }
        }
        choices
    }
}
