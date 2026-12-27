//! Fix tasks created from review threads and failed CI.

use super::context::{Ctx, MappedRepo};
use super::persist::LinkSeed;
use super::service::ForgeService;
use crate::{AppResult, ProjectScope};
use kas_domain::{AgentStatus, ForgeLink, ForgeLinkKind, Task, TaskSpec, TaskTitle};

/// A pending fix: what the task is called, what it says and which link tracks it.
pub(super) struct NewFix {
    pub(super) title: TaskTitle,
    pub(super) description: String,
    pub(super) kind: ForgeLinkKind,
    pub(super) url: String,
}

impl ForgeService {
    /// Creates a Todo fix task for `pr` and its link. The task works on the pull request's own
    /// branch (the spec says so) and goes to the original assignee when that agent is idle.
    pub(super) async fn create_fix_task(
        &self,
        ctx: &Ctx,
        pr: &ForgeLink,
        fix: NewFix,
    ) -> AppResult<Task> {
        let original = self.deps.tasks.get(pr.task()).await?;
        let role = match &original {
            Some(task) => task.role().clone(),
            None => match ctx.mapped(pr.repo()) {
                Some(repo) => self.default_role(ctx, repo).await?,
                None => kas_domain::RoleName::new("core")?,
            },
        };
        let branch = pr_branch(pr);
        let spec = TaskSpec {
            description: format!(
                "{}\n\nWork on branch `{branch}` (the pull request branch) and push to it. \
                 Request your workspace on that branch; do not create a new branch.",
                fix.description
            ),
            acceptance: vec!["The pull request branch contains the fix.".into()],
            ..TaskSpec::default()
        };
        let task = self.tasks.create(ctx.id(), fix.title, spec, role).await?;
        let task = self.assign_if_idle(ctx, task, original.as_ref()).await?;
        let seed = LinkSeed {
            task: task.id(),
            repo: pr.repo(),
            kind: fix.kind,
            number: pr.number(),
            url: fix.url,
        };
        self.create_link(ctx.id(), seed).await?;
        Ok(task)
    }

    async fn assign_if_idle(
        &self,
        ctx: &Ctx,
        task: Task,
        original: Option<&Task>,
    ) -> AppResult<Task> {
        let Some(agent_id) = original.and_then(Task::assignee) else {
            return Ok(task);
        };
        let idle = self
            .deps
            .agents
            .get(agent_id)
            .await?
            .is_some_and(|agent| matches!(agent.status(), AgentStatus::Idle));
        if !idle {
            return Ok(task);
        }
        self.tasks
            .assign(ProjectScope::Project(ctx.id()), task.id(), Some(agent_id))
            .await
    }

    /// Tasks behind `Thread` / `CiFailure` links of one pull request, newest links included.
    pub(super) fn fix_links<'a>(
        links: &'a [ForgeLink],
        repo: &MappedRepo,
        pr: u64,
    ) -> Vec<&'a ForgeLink> {
        links
            .iter()
            .filter(|item| item.repo() == repo.repo && item.number() == pr)
            .filter(|item| {
                matches!(
                    item.kind(),
                    ForgeLinkKind::Thread { .. } | ForgeLinkKind::CiFailure { .. }
                )
            })
            .collect()
    }

    /// How many fix tasks of the pull request are not Done yet.
    pub(super) async fn open_fix_tasks(
        &self,
        links: &[ForgeLink],
        repo: &MappedRepo,
        pr: u64,
    ) -> AppResult<usize> {
        let mut open = 0;
        for link in Self::fix_links(links, repo, pr) {
            let done = self.deps.tasks.get(link.task()).await?.is_none_or(|task| {
                matches!(
                    task.status(),
                    kas_domain::TaskStatus::Done | kas_domain::TaskStatus::Cancelled
                )
            });
            if !done {
                open += 1;
            }
        }
        Ok(open)
    }
}

/// Branch of a pull-request link.
pub(super) fn pr_branch(link: &ForgeLink) -> String {
    match link.kind() {
        ForgeLinkKind::PullRequest { branch, .. } => branch.clone(),
        _ => String::new(),
    }
}
