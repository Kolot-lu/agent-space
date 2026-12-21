//! Daemon checks that run when a worker completes a task.

use super::RulesService;
use crate::ports::{CompletionGate, GateFailure};
use crate::services::CommandService;
use crate::services::lookup::{load_project, not_found};
use crate::{AppResult, CommandFilter, Deps};
use kas_domain::{
    AgentWorkspace, CommandRun, CommandStatus, DaemonCheck, Project, RepoId, RepoPath, RuleCheck,
    RuleGlob, Task, format_repo_path, glob_parts, parse_repo_path,
};
use std::collections::HashMap;
use std::sync::Arc;

/// How many outside paths a failed owned-paths check lists before `+N more`.
const OUTSIDE_PATH_CAP: usize = 5;

/// [`CompletionGate`] that evaluates daemon checks on rules that match the task.
pub struct RuleGate {
    rules: Arc<RulesService>,
    deps: Deps,
    commands: Arc<CommandService>,
}

impl RuleGate {
    /// Builds a gate over the process-wide rules service, deps and command queue.
    #[must_use]
    pub fn new(rules: Arc<RulesService>, deps: Deps, commands: Arc<CommandService>) -> Self {
        Self {
            rules,
            deps,
            commands,
        }
    }
}

#[async_trait::async_trait]
impl CompletionGate for RuleGate {
    async fn check(&self, task: &Task) -> AppResult<Vec<GateFailure>> {
        let target = self.rules.target_for_task(task).await?;
        let views = self.rules.for_target(task.project_id(), &target).await?;
        let linked: Vec<_> = views
            .into_iter()
            .filter(|view| {
                view.meta
                    .enforced_by()
                    .iter()
                    .any(|check| check.daemon().is_some())
            })
            .collect();
        if linked.is_empty() {
            return Ok(Vec::new());
        }
        let mut outcomes = HashMap::new();
        for view in &linked {
            for check in view.meta.enforced_by().iter().filter_map(RuleCheck::daemon) {
                if outcomes.contains_key(&check) {
                    continue;
                }
                outcomes.insert(check, self.evaluate(task, check).await?);
            }
        }
        let mut failures = Vec::new();
        for view in &linked {
            for check in view.meta.enforced_by().iter().filter_map(RuleCheck::daemon) {
                if let Some(Some(detail)) = outcomes.get(&check) {
                    failures.push(GateFailure {
                        rule: view.record.id(),
                        title: view.record.title().to_owned(),
                        check,
                        detail: detail.clone(),
                    });
                }
            }
        }
        Ok(failures)
    }
}

impl RuleGate {
    async fn evaluate(&self, task: &Task, check: DaemonCheck) -> AppResult<Option<String>> {
        match check {
            DaemonCheck::OwnedPathsOnly => self.owned_paths(task).await,
            DaemonCheck::TestsPass => Ok(self.tests_pass(task)),
        }
    }

    async fn owned_paths(&self, task: &Task) -> AppResult<Option<String>> {
        let files = &task.spec().files;
        if files.is_empty() {
            return Ok(None);
        }
        let Some(agent_id) = task.assignee() else {
            return Ok(None);
        };
        let agent = not_found(
            "agent",
            agent_id.to_string(),
            self.deps.agents.get(agent_id).await?,
        )?;
        let Some(workspace) = agent.workspace() else {
            return Ok(None);
        };
        if matches!(workspace, AgentWorkspace::InPlace { .. }) {
            return Ok(None);
        }
        let loaded = load_project(&self.deps, task.project_id()).await?;
        let mut outside = Vec::new();
        for checkout in workspace.checkouts() {
            let Some(repo) = loaded
                .repos()
                .iter()
                .find(|item| item.id() == checkout.repo)
            else {
                continue;
            };
            let changed = self
                .deps
                .workspace
                .changed_paths(&checkout.path, repo.default_branch())
                .await?;
            for path in changed {
                if path_allowed(&loaded, checkout.repo, &path, files) {
                    continue;
                }
                outside.push(format_repo_path(
                    &loaded,
                    &RepoPath {
                        repo: checkout.repo,
                        path,
                    },
                ));
            }
        }
        if outside.is_empty() {
            return Ok(None);
        }
        Ok(Some(outside_detail(&outside)))
    }

    fn tests_pass(&self, task: &Task) -> Option<String> {
        let assignee = task.assignee()?;
        let started = task.started_at();
        let runs = self.commands.list(CommandFilter {
            project: None,
            agent: Some(assignee),
            include_finished: true,
        });
        let mut qualifying: Vec<&CommandRun> = runs
            .iter()
            .filter(|run| is_test_run(run.argv()) && started_in_window(run, started))
            .filter(|run| run.status().is_finished())
            .collect();
        qualifying.sort_by(|left, right| {
            left.finished_at()
                .cmp(&right.finished_at())
                .then_with(|| left.queued_at().cmp(&right.queued_at()))
                .then_with(|| left.id().cmp(&right.id()))
        });
        match qualifying.last() {
            None => Some("no test run through run_command since the task started".into()),
            Some(run) => match run.status() {
                CommandStatus::Exited { code: 0 } => None,
                CommandStatus::Exited { code } => Some(format!("last test run exited with {code}")),
                other => Some(failure_text(other)),
            },
        }
    }
}

fn path_allowed(project: &Project, repo: RepoId, path: &str, files: &[String]) -> bool {
    files
        .iter()
        .any(|entry| spec_covers(project, repo, entry, path))
}

fn spec_covers(project: &Project, repo: RepoId, entry: &str, path: &str) -> bool {
    if entry.contains('*') || entry.contains('?') {
        let (limit, pattern) = glob_parts(project, entry);
        if limit.is_some_and(|id| id != repo) {
            return false;
        }
        return RuleGlob::new(pattern).is_ok_and(|glob| glob.matches(path));
    }
    let Ok(parsed) = parse_repo_path(project, entry) else {
        return false;
    };
    if parsed.repo != repo {
        return false;
    }
    if let Some(folder) = parsed.path.strip_suffix('/') {
        return path == folder || path.starts_with(&parsed.path);
    }
    path == parsed.path
}

fn outside_detail(paths: &[String]) -> String {
    let shown = paths
        .iter()
        .take(OUTSIDE_PATH_CAP)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let extra = paths.len().saturating_sub(OUTSIDE_PATH_CAP);
    if extra == 0 {
        shown
    } else {
        format!("{shown} +{extra} more")
    }
}

fn is_test_run(argv: &[String]) -> bool {
    argv.iter()
        .any(|word| matches!(word.as_str(), "test" | "nextest" | "ci"))
}

fn started_in_window(run: &CommandRun, started: Option<time::OffsetDateTime>) -> bool {
    let Some(task_started) = started else {
        return false;
    };
    run.started_at().is_some_and(|at| at >= task_started)
}

fn failure_text(status: &CommandStatus) -> String {
    match status {
        CommandStatus::Failed { message } => message.clone(),
        CommandStatus::Killed { reason, .. } => reason.clone(),
        CommandStatus::Cancelled { .. } => "cancelled".into(),
        CommandStatus::Exited { code } => format!("last test run exited with {code}"),
        CommandStatus::Queued { .. } | CommandStatus::Running { .. } => {
            "last test run did not finish".into()
        }
    }
}
