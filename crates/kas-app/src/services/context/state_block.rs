//! [`ContextService::state_block`]: a bounded note that tells an agent where it was.

use super::ContextService;
use super::state_text::{Section, StateText, cut_bytes};
use crate::AppResult;
use crate::services::agent_worktree::{CheckoutResolution, resolve_agent_checkouts};
use crate::services::lookup::not_found;
use kas_domain::{AgentId, Task, TaskStatus};

/// Largest state block, in bytes.
pub const STATE_BUDGET: usize = 2048;
/// Report summaries listed as decisions.
const DECISIONS: usize = 3;
/// Changed files listed before the rest are left to the pointer.
const FILES: usize = 8;
/// Open questions listed.
const QUESTIONS: usize = 3;

impl ContextService {
    /// Builds the state block for `agent`: current task, plan node, last decisions, open
    /// questions and changed files, each cut to one line and ending with a pointer to
    /// `get_task_context`. At most [`STATE_BUDGET`] bytes; empty sections are skipped.
    ///
    /// Returns an empty string when the agent has no unfinished task.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the agent is missing, or port failures.
    pub async fn state_block(&self, agent: AgentId) -> AppResult<String> {
        let loaded = not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )?;
        let tasks = self.deps.tasks.list_by_project(loaded.project_id()).await?;
        let Some(task) = current_task(tasks, agent) else {
            return Ok(String::new());
        };
        let sections = vec![
            Section::new("Plan step", 20, self.plan_step(&task).await?),
            Section::new("Last decisions", 30, self.recent_decisions(&task).await?),
            Section::new("Open questions", 40, self.open_questions(agent).await?),
            Section::new("Files touched", 50, self.files_touched(&task).await),
        ];
        let id = task.id();
        let text = StateText {
            head: vec![
                "Your context was compacted or resumed. Continue from this state:".to_owned(),
                cut_bytes(
                    &format!(
                        "Task {id}: {} [{}]",
                        task.title().as_str(),
                        task.status().name()
                    ),
                    300,
                ),
            ],
            sections,
            tail: format!("Details: get_task_context(\"{id}\")"),
        };
        Ok(text.render(STATE_BUDGET))
    }

    async fn plan_step(&self, task: &Task) -> AppResult<Vec<String>> {
        let Some(plans) = self.plans.as_deref() else {
            return Ok(Vec::new());
        };
        let Some(first) = task.nodes().first() else {
            return Ok(Vec::new());
        };
        let nodes = plans.nodes(task.project_id()).await?;
        Ok(nodes
            .iter()
            .find(|node| node.id() == *first)
            .map(|node| format!("{}: {}", node.id(), node.title()))
            .into_iter()
            .collect())
    }

    async fn recent_decisions(&self, task: &Task) -> AppResult<Vec<String>> {
        let Some(reports) = self.reports.as_deref() else {
            return Ok(Vec::new());
        };
        let all = reports.list_by_task(task.id()).await?;
        let skip = all.len().saturating_sub(DECISIONS);
        Ok(all[skip..]
            .iter()
            .rev()
            .map(|report| report.summary().to_owned())
            .collect())
    }

    async fn open_questions(&self, agent: AgentId) -> AppResult<Vec<String>> {
        let Some(questions) = self.questions.as_deref() else {
            return Ok(Vec::new());
        };
        let open = questions.list_open_by_asker(agent).await?;
        Ok(open
            .iter()
            .take(QUESTIONS)
            .map(|question| question.text().to_owned())
            .collect())
    }

    /// Repo-qualified changed paths; a git or resolve failure just leaves the section empty.
    async fn files_touched(&self, task: &Task) -> Vec<String> {
        let Ok(CheckoutResolution::Worktrees { checkouts, .. }) =
            resolve_agent_checkouts(&self.deps, task).await
        else {
            return Vec::new();
        };
        let mut files = Vec::new();
        for resolved in checkouts {
            let live = self
                .deps
                .workspace
                .changed_paths(&resolved.worktree, &resolved.default_branch)
                .await
                .unwrap_or_default();
            files.extend(
                live.into_iter()
                    .map(|path| format!("{}:{path}", resolved.repo_name)),
            );
        }
        let extra = files.len().saturating_sub(FILES);
        files.truncate(FILES);
        if extra > 0 {
            files.push(format!("… and {extra} more"));
        }
        files
    }
}

/// The agent's unfinished task: in progress first, then blocked, review, todo.
fn current_task(tasks: Vec<Task>, agent: AgentId) -> Option<Task> {
    tasks
        .into_iter()
        .filter(|task| task.assignee() == Some(agent))
        .filter(|task| !matches!(task.status(), TaskStatus::Done))
        .min_by_key(|task| match task.status() {
            TaskStatus::InProgress => 0,
            TaskStatus::Blocked { .. } => 1,
            TaskStatus::Review => 2,
            _ => 3,
        })
}
