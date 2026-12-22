//! Merge a pull request through the API once it is ready.

use super::context::Ctx;
use super::service::ForgeService;
use crate::AppResult;
use crate::ports::{ForgePr, MergeResult};
use kas_domain::{CiState, ForgeLink, PrState};

impl ForgeService {
    /// One merge attempt per ready pull request. A refusal blocks the link and is retried on
    /// the next cycle, never in a loop.
    pub(super) async fn try_merges(&self, ctx: &Ctx) -> AppResult<()> {
        let links = self.links.list_project(ctx.id()).await?;
        for (link, repo) in self.open_prs(ctx).await? {
            let Some(pr) = ctx.cached_pr(link.id()) else {
                continue;
            };
            if !self.ready(ctx, &link, &pr, &links).await? {
                continue;
            }
            let result = ctx
                .client
                .merge_pr(&ctx.auth, &repo.slug, link.number(), &pr.head_sha)
                .await?;
            match result {
                MergeResult::Merged { sha } => {
                    self.mark_merged(ctx, &link, repo, Some(sha)).await?;
                }
                MergeResult::NotMergeable { reason } => {
                    let reason = ctx.scrub(&reason);
                    self.update_link(&link, |fields| fields.blocked = Some(reason))
                        .await?;
                }
                MergeResult::HeadChanged => {}
            }
        }
        Ok(())
    }

    /// Open, mergeable, CI green when required, no unresolved threads, no open fix tasks.
    async fn ready(
        &self,
        ctx: &Ctx,
        link: &ForgeLink,
        pr: &ForgePr,
        links: &[ForgeLink],
    ) -> AppResult<bool> {
        let green = !ctx.settings.require_ci_green() || *link.ci() == CiState::Success;
        if pr.state != PrState::Open || pr.mergeable != Some(true) || !green {
            return Ok(false);
        }
        let Some(repo) = ctx.mapped(link.repo()) else {
            return Ok(false);
        };
        if self.open_fix_tasks(links, repo, link.number()).await? > 0 {
            return Ok(false);
        }
        let threads = ctx
            .client
            .list_threads(&ctx.auth, &repo.slug, link.number())
            .await?;
        Ok(threads.iter().all(|thread| thread.resolved))
    }
}
