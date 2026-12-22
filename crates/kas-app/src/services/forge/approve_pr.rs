//! Opening the pull request for an approved branch.

use super::context::{Ctx, MappedRepo};
use super::persist::LinkSeed;
use super::service::ForgeService;
use crate::AppResult;
use crate::ports::NewPullRequest;
use crate::services::review::RepoReview;
use kas_domain::{ForgeLink, ForgeLinkKind, RepoId, Task};

impl ForgeService {
    pub(super) async fn open_pr(
        &self,
        ctx: &Ctx,
        task: &Task,
        review: &RepoReview,
        repo: &MappedRepo,
        links: &[ForgeLink],
        sha: &str,
    ) -> AppResult<ForgeLink> {
        let request = NewPullRequest {
            title: ctx.scrub(task.title().as_str()),
            body: ctx.scrub(&pr_body(task, links, repo.repo)),
            head: review.review.branch.clone(),
            base: review.review.target.clone(),
        };
        let pr = ctx
            .client
            .create_pr(&ctx.auth, &repo.slug, &request)
            .await?;
        let head = if pr.head_sha.is_empty() {
            sha.to_owned()
        } else {
            pr.head_sha.clone()
        };
        let seed = LinkSeed {
            task: task.id(),
            repo: repo.repo,
            kind: ForgeLinkKind::PullRequest {
                branch: review.review.branch.clone(),
                head_sha: head,
            },
            number: pr.number,
            url: pr.url.clone(),
        };
        self.create_link(ctx.id(), seed).await
    }
}

fn pr_body(task: &Task, links: &[ForgeLink], repo: RepoId) -> String {
    let report = task
        .summary()
        .map_or_else(|| task.title().as_str().to_owned(), str::to_owned);
    let closes = links
        .iter()
        .find(|item| item.repo() == repo && matches!(item.kind(), ForgeLinkKind::Issue))
        .map(|item| format!("\n\nCloses #{}", item.number()));
    format!("{report}{}", closes.unwrap_or_default())
}
