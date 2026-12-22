//! One poll cycle: issue import, open PRs, threads, CI, merge attempt, close finished issues.

use super::context::Ctx;
use super::service::ForgeService;
use crate::AppResult;
use kas_domain::ProjectId;

impl ForgeService {
    /// Runs every phase once. `Ok(false)` when the project is no longer connected.
    pub(super) async fn run_cycle(&self, project: ProjectId) -> AppResult<bool> {
        let Some(ctx) = self.load_ctx(project).await? else {
            return Ok(false);
        };
        self.phases(&ctx)
            .await
            .map_err(|err| ctx.scrub_error(&err))?;
        Ok(true)
    }

    async fn phases(&self, ctx: &Ctx) -> AppResult<()> {
        self.import_issues(ctx).await?;
        self.refresh_prs(ctx).await?;
        self.sync_threads(ctx).await?;
        self.sync_ci(ctx).await?;
        self.try_merges(ctx).await?;
        self.close_finished_issues(ctx).await
    }
}
