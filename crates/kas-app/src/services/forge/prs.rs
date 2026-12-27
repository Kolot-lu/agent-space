//! Open pull requests: refresh state, pick up human merges and closes, finish merged tasks.

use super::context::{Ctx, MappedRepo};
use super::service::ForgeService;
use crate::ports::ForgePr;
use crate::services::agent_worktree::{CheckoutResolution, resolve_agent_checkouts};
use crate::{AppResult, ProjectScope, RepoMerge};
use kas_domain::{ForgeLink, ForgeLinkKind, PrState, Task, TaskStatus};

impl ForgeService {
    /// Open pull-request links of mapped repos, freshly loaded, each with its repo.
    pub(super) async fn open_prs<'a>(
        &self,
        ctx: &'a Ctx,
    ) -> AppResult<Vec<(ForgeLink, &'a MappedRepo)>> {
        Ok(self
            .links
            .list_project(ctx.id())
            .await?
            .into_iter()
            .filter(|link| {
                matches!(link.kind(), ForgeLinkKind::PullRequest { .. })
                    && link.state() == PrState::Open
            })
            .filter_map(|link| ctx.mapped(link.repo()).map(|repo| (link, repo)))
            .collect())
    }

    /// Reads state, head and mergeability of every open pull request.
    pub(super) async fn refresh_prs(&self, ctx: &Ctx) -> AppResult<()> {
        for (link, repo) in self.open_prs(ctx).await? {
            let pr = ctx
                .client
                .get_pr(&ctx.auth, &repo.slug, link.number())
                .await?;
            match pr.state {
                PrState::Merged => self.mark_merged(ctx, &link, repo, None).await?,
                PrState::Closed => self.mark_closed(ctx, &link).await?,
                PrState::Open => {
                    self.record_head(&link, &pr).await?;
                    ctx.remember_pr(link.id(), pr);
                }
            }
        }
        Ok(())
    }

    async fn record_head(&self, link: &ForgeLink, pr: &ForgePr) -> AppResult<()> {
        let ForgeLinkKind::PullRequest { branch, head_sha } = link.kind() else {
            return Ok(());
        };
        if *head_sha == pr.head_sha {
            return Ok(());
        }
        self.retarget_pr(link, branch, &pr.head_sha).await?;
        Ok(())
    }

    async fn mark_closed(&self, ctx: &Ctx, link: &ForgeLink) -> AppResult<()> {
        self.update_link(link, |fields| {
            fields.state = PrState::Closed;
            fields.blocked = None;
        })
        .await?;
        let body = format!(
            "Pull request #{} was closed on the forge without merging. The task stays in Review.",
            link.number()
        );
        self.tell(ctx, &body).await?;
        Ok(())
    }

    /// Records a merge (ours or a human's), cleans up and finishes the task once every pull
    /// request of the task is merged.
    pub(super) async fn mark_merged(
        &self,
        ctx: &Ctx,
        link: &ForgeLink,
        repo: &MappedRepo,
        merge_sha: Option<String>,
    ) -> AppResult<()> {
        let merged = self
            .update_link(link, |fields| {
                fields.state = PrState::Merged;
                fields.blocked = None;
            })
            .await?;
        let Some(task) = self.deps.tasks.get(link.task()).await? else {
            return Ok(());
        };
        self.sync_checkout(&task, repo).await;
        self.delete_merged_branch(ctx, &merged, repo).await;
        self.finish_if_all_merged(ctx, &task, &merged, merge_sha)
            .await
    }

    async fn sync_checkout(&self, task: &Task, repo: &MappedRepo) {
        let Ok(CheckoutResolution::Worktrees { checkouts, .. }) =
            resolve_agent_checkouts(&self.deps, task).await
        else {
            return;
        };
        let Some(checkout) = checkouts.iter().find(|item| item.repo_id == repo.repo) else {
            return;
        };
        if let Err(err) = self
            .deps
            .workspace
            .sync_worktree(&checkout.worktree, &repo.default_branch)
            .await
        {
            tracing::warn!(%err, "forge: syncing the agent checkout after merge failed");
        }
    }

    async fn delete_merged_branch(&self, ctx: &Ctx, link: &ForgeLink, repo: &MappedRepo) {
        if !ctx.settings.delete_branch_after_merge() {
            return;
        }
        let ForgeLinkKind::PullRequest { branch, .. } = link.kind() else {
            return;
        };
        if let Err(err) = ctx
            .client
            .delete_branch(&ctx.auth, &repo.slug, branch)
            .await
        {
            tracing::warn!(err = %ctx.scrub_error(&err), "forge: deleting the merged branch failed");
        }
    }

    async fn finish_if_all_merged(
        &self,
        ctx: &Ctx,
        task: &Task,
        merged: &ForgeLink,
        merge_sha: Option<String>,
    ) -> AppResult<()> {
        if *task.status() != TaskStatus::Review {
            return Ok(());
        }
        let prs: Vec<ForgeLink> = self
            .links
            .list_task(task.id())
            .await?
            .into_iter()
            .filter(|item| matches!(item.kind(), ForgeLinkKind::PullRequest { .. }))
            .collect();
        if prs.iter().any(|item| item.state() != PrState::Merged) {
            return Ok(());
        }
        let landed: Vec<RepoMerge> = prs
            .iter()
            .map(|item| RepoMerge {
                note: None,
                repo: item.repo(),
                repo_name: ctx
                    .mapped(item.repo())
                    .map_or_else(|| "repo".to_owned(), |repo| repo.name.clone()),
                commit: if item.id() == merged.id() {
                    merge_sha.clone()
                } else {
                    head_of(item)
                },
            })
            .collect();
        self.review()?
            .finish_done(ProjectScope::Project(ctx.id()), task, &landed, None)
            .await
    }
}

fn head_of(link: &ForgeLink) -> Option<String> {
    match link.kind() {
        ForgeLinkKind::PullRequest { head_sha, .. } => Some(head_sha.clone()),
        _ => None,
    }
}
