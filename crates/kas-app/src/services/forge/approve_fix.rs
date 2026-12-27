//! Approving a fix task: its work goes to the pull-request branch of the original task.

use super::approve::{ForgeApproval, Pair, Step};
use super::context::{Ctx, MappedRepo};
use super::fix::pr_branch;
use super::service::ForgeService;
use crate::services::agent_worktree::ResolvedWorktree;
use crate::{AppError, AppResult};
use kas_domain::{ForgeLink, ForgeLinkKind, PrState, Task, TaskId};

impl ForgeService {
    /// Fix task: push to the pull-request branch, reply and resolve; no new pull request.
    pub(super) async fn approve_fix(
        &self,
        ctx: &Ctx,
        task: &Task,
        mapped: &[(Pair<'_>, &MappedRepo)],
        links: &[ForgeLink],
    ) -> AppResult<ForgeApproval> {
        let all = self.links.list_project(ctx.id()).await?;
        for fix in links.iter().filter(|item| is_fix(item)) {
            let Some((pair, repo)) = mapped.iter().find(|(pair, _)| pair.0.repo == fix.repo())
            else {
                continue;
            };
            let pr = pull_request_of(&all, fix)?;
            if pair.0.review.branch != pr_branch(pr) {
                return Err(AppError::Validation(format!(
                    "the fix must be made on the pull request branch `{}`",
                    pr_branch(pr)
                )));
            }
            let sha = match self.publish(ctx, task, *pair, repo, Some(pr)).await? {
                Ok(sha) => sha,
                Err(Step::Stop(outcome)) => return Ok(ForgeApproval::Stop(outcome)),
                Err(_) => return Ok(ForgeApproval::NotApplicable),
            };
            self.move_hand_in(task, pr.task(), pair.1).await?;
            self.finish_fix(ctx, repo, fix, &sha).await?;
        }
        Ok(ForgeApproval::FixPushed)
    }

    /// Tasks whose open pull requests `task` fixes.
    pub(crate) async fn fixed_tasks(&self, task: &Task) -> AppResult<Vec<TaskId>> {
        let links = self.links.list_task(task.id()).await?;
        if !is_fix_task(&links) {
            return Ok(Vec::new());
        }
        let all = self.links.list_project(task.project_id()).await?;
        Ok(links
            .iter()
            .filter(|item| is_fix(item))
            .filter_map(|fix| pull_request_of(&all, fix).ok())
            .map(ForgeLink::task)
            .collect())
    }

    /// The fix is now the head of the pull request, so approving the original task again
    /// must not push its older commit.
    async fn move_hand_in(
        &self,
        fix: &Task,
        original: TaskId,
        paths: &ResolvedWorktree,
    ) -> AppResult<()> {
        let repo = paths.repo_id;
        let (Some(point), Some(mut task)) =
            (fix.hand_in(repo), self.deps.tasks.get(original).await?)
        else {
            return Ok(());
        };
        let mut points = task.hand_ins().to_vec();
        let Some(old) = points.iter_mut().find(|item| item.repo == repo) else {
            return Ok(());
        };
        old.commit.clone_from(&point.commit);
        self.deps
            .workspace
            .keep_commit(&paths.repo, &original.to_string(), &point.commit)
            .await?;
        task.set_hand_ins(points);
        self.deps.tasks.save(&task).await
    }

    async fn finish_fix(
        &self,
        ctx: &Ctx,
        repo: &MappedRepo,
        fix: &ForgeLink,
        sha: &str,
    ) -> AppResult<()> {
        if let ForgeLinkKind::Thread { thread_id, .. } = fix.kind() {
            let short: String = sha.chars().take(7).collect();
            ctx.client
                .reply_and_resolve(
                    &ctx.auth,
                    &repo.slug,
                    fix.number(),
                    thread_id,
                    &format!("Fixed in {short}"),
                )
                .await?;
        }
        self.update_link(fix, |fields| fields.state = PrState::Closed)
            .await?;
        Ok(())
    }
}

pub(super) fn is_fix(link: &ForgeLink) -> bool {
    link.state() == PrState::Open
        && matches!(
            link.kind(),
            ForgeLinkKind::Thread { .. } | ForgeLinkKind::CiFailure { .. }
        )
}

pub(super) fn is_fix_task(links: &[ForgeLink]) -> bool {
    links.iter().any(is_fix)
}

fn pull_request_of<'a>(all: &'a [ForgeLink], fix: &ForgeLink) -> AppResult<&'a ForgeLink> {
    all.iter()
        .find(|item| {
            item.repo() == fix.repo()
                && item.number() == fix.number()
                && matches!(item.kind(), ForgeLinkKind::PullRequest { .. })
                && item.state() == PrState::Open
        })
        .ok_or_else(|| AppError::Validation("the pull request is no longer open".into()))
}
