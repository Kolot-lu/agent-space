//! Usage summary reads.

use super::{UsageService, UsageSummary, window_start};
use crate::ports::{OutputBytes, OutputBytesFilter, UsageFilter};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{DailyTokens, ProjectId, TokenUsage, UsageGroup, UsageRow, UsageWindow};
use time::OffsetDateTime;

impl UsageService {
    /// Today, this week, grouped rows and the last seven daily buckets.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the scope cannot see `project`, or storage failures.
    pub async fn summary(
        &self,
        scope: ProjectScope,
        project: Option<ProjectId>,
        window: UsageWindow,
        group: UsageGroup,
    ) -> AppResult<UsageSummary> {
        let project = scoped_project(scope, project)?;
        if let Some(id) = project {
            crate::services::lookup::load_project(&self.deps, id).await?;
        }
        let now = self.now();
        let today = self
            .repo
            .sum(self.filter(project, window_start(UsageWindow::Today, now, self.offset)))
            .await?;
        let this_week = self
            .repo
            .sum(self.filter(
                project,
                window_start(UsageWindow::ThisWeek, now, self.offset),
            ))
            .await?;
        let since = window_start(window, now, self.offset);
        let totals = self.repo.totals(self.filter(project, since), group).await?;
        let rows = self.label_rows(group, totals).await?;
        let daily = self.last_seven(project, now).await?;
        let output = self.output_totals(project, since).await;
        Ok(UsageSummary {
            today,
            this_week,
            rows,
            daily,
            output,
        })
    }

    async fn output_totals(
        &self,
        project: Option<ProjectId>,
        since: OffsetDateTime,
    ) -> OutputBytes {
        let Some(repo) = self.output_bytes() else {
            return OutputBytes::default();
        };
        match repo
            .totals(OutputBytesFilter {
                project,
                agent: None,
                since,
            })
            .await
        {
            Ok(totals) => totals,
            Err(err) => {
                tracing::warn!(%err, "command output byte totals failed");
                OutputBytes::default()
            }
        }
    }

    fn filter(&self, project: Option<ProjectId>, since: OffsetDateTime) -> UsageFilter {
        UsageFilter {
            project,
            since,
            task: None,
            role: None,
            offset: self.offset,
        }
    }

    async fn last_seven(
        &self,
        project: Option<ProjectId>,
        now: OffsetDateTime,
    ) -> AppResult<Vec<DailyTokens>> {
        let since = window_start(UsageWindow::Last7Days, now, self.offset);
        self.repo.daily(self.filter(project, since), 7).await
    }

    async fn label_rows(
        &self,
        group: UsageGroup,
        totals: Vec<(String, TokenUsage)>,
    ) -> AppResult<Vec<UsageRow>> {
        let grand: u64 = totals
            .iter()
            .map(|(_, usage)| usage.total())
            .fold(0_u64, u64::saturating_add);
        let mut rows = Vec::new();
        for (key, tokens) in totals {
            let label = self.label_for(group, &key).await?;
            let share = if grand == 0 {
                0.0
            } else {
                kas_domain::token_percent(tokens.total(), grand)
            };
            rows.push(UsageRow::new(key, label, tokens, share));
        }
        Ok(rows)
    }

    async fn label_for(&self, group: UsageGroup, key: &str) -> AppResult<String> {
        if key.is_empty() {
            return Ok("none".into());
        }
        match group {
            UsageGroup::Role | UsageGroup::Model => Ok(key.to_owned()),
            UsageGroup::Project => self.project_label(key).await,
            UsageGroup::Agent => self.agent_label(key).await,
            UsageGroup::Task => self.task_label(key).await,
        }
    }

    async fn project_label(&self, key: &str) -> AppResult<String> {
        let Ok(id) = key.parse::<ProjectId>() else {
            return Ok(key.to_owned());
        };
        Ok(self.deps.projects.get(id).await?.map_or_else(
            || key.to_owned(),
            |project| project.name().as_str().to_owned(),
        ))
    }

    async fn agent_label(&self, key: &str) -> AppResult<String> {
        let Ok(id) = key.parse::<kas_domain::AgentId>() else {
            return Ok(key.to_owned());
        };
        Ok(self
            .deps
            .agents
            .get(id)
            .await?
            .map_or_else(|| key.to_owned(), |agent| agent.name().as_str().to_owned()))
    }

    async fn task_label(&self, key: &str) -> AppResult<String> {
        let Ok(id) = key.parse::<kas_domain::TaskId>() else {
            return Ok(key.to_owned());
        };
        Ok(self
            .deps
            .tasks
            .get(id)
            .await?
            .map_or_else(|| key.to_owned(), |task| task.title().as_str().to_owned()))
    }
}

pub(crate) fn scoped_project(
    scope: ProjectScope,
    project: Option<ProjectId>,
) -> AppResult<Option<ProjectId>> {
    match (scope, project) {
        (ProjectScope::Owner, value) => Ok(value),
        (ProjectScope::Project(id), None) => Ok(Some(id)),
        (ProjectScope::Project(id), Some(asked)) if asked == id => Ok(Some(id)),
        (ProjectScope::Project(_), Some(asked)) => Err(AppError::NotFound {
            entity: "project",
            id: asked.to_string(),
        }),
    }
}
