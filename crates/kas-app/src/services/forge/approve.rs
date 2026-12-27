//! The approve hook: push the agent branch and open a pull request, or push a fix task's
//! work to the existing pull-request branch.

use super::approve_fix::is_fix_task;
use super::context::{Ctx, MappedRepo, push_url};
use super::service::ForgeService;
use crate::ports::PushOutcome;
use crate::services::agent_worktree::ResolvedWorktree;
use crate::services::review::{ApproveOutcome, OpenedPr, RepoFiles, RepoReview, ReviewService};
use crate::{AppError, AppResult, CandidateOutcome};
use kas_domain::{ForgeLink, ForgeLinkKind, PrState, RepoId, Task, TaskId};
use std::sync::Arc;

pub(super) type Pair<'a> = (&'a RepoReview, &'a ResolvedWorktree);

/// What the forge decided for an approve.
#[derive(Debug)]
pub(crate) enum ForgeApproval {
    /// The forge is not involved: every checkout follows the local path.
    NotApplicable,
    /// Refused or stopped; hand this outcome back unchanged.
    Stop(ApproveOutcome),
    /// A fix task's work reached the pull-request branch; the task is done.
    FixPushed,
    /// Pull requests are open; `local` checkouts still follow the local path.
    Opened {
        prs: Vec<OpenedPr>,
        local: Vec<RepoId>,
    },
}

pub(super) enum Step {
    Opened(OpenedPr),
    Empty,
    Stop(ApproveOutcome),
}

impl ReviewService {
    /// Binds the forge service used by approve for mapped repositories.
    pub fn bind_forge(&self, forge: Arc<ForgeService>) {
        *crate::services::lock(&self.forge) = Some(forge);
    }

    /// Tasks whose pull requests `task` fixes; their work may be merged along with it.
    pub(crate) async fn fixed_tasks(&self, task: &Task) -> AppResult<Vec<TaskId>> {
        let Some(forge) = crate::services::lock(&self.forge).clone() else {
            return Ok(Vec::new());
        };
        forge.fixed_tasks(task).await
    }

    pub(crate) async fn forge_approval(
        &self,
        task: &Task,
        pairs: &[Pair<'_>],
    ) -> AppResult<ForgeApproval> {
        let Some(forge) = crate::services::lock(&self.forge).clone() else {
            return Ok(ForgeApproval::NotApplicable);
        };
        forge.approve(task, pairs).await
    }
}

impl ForgeService {
    async fn approve(&self, task: &Task, pairs: &[Pair<'_>]) -> AppResult<ForgeApproval> {
        let Some(ctx) = self.load_ctx(task.project_id()).await? else {
            return Ok(ForgeApproval::NotApplicable);
        };
        if !ctx.settings.pr_on_approve() {
            return Ok(ForgeApproval::NotApplicable);
        }
        let mapped: Vec<(Pair<'_>, &MappedRepo)> = pairs
            .iter()
            .filter_map(|pair| ctx.mapped(pair.0.repo).map(|repo| (*pair, repo)))
            .collect();
        if mapped.is_empty() {
            return Ok(ForgeApproval::NotApplicable);
        }
        let links = self.links.list_task(task.id()).await?;
        let result = if is_fix_task(&links) {
            self.approve_fix(&ctx, task, &mapped, &links).await
        } else {
            let local = pairs
                .iter()
                .map(|pair| pair.0.repo)
                .filter(|repo| ctx.mapped(*repo).is_none())
                .collect();
            self.open_all(&ctx, task, &mapped, &links, local).await
        };
        result.map_err(|err| ctx.scrub_error(&err))
    }

    async fn open_all(
        &self,
        ctx: &Ctx,
        task: &Task,
        mapped: &[(Pair<'_>, &MappedRepo)],
        links: &[ForgeLink],
        mut local: Vec<RepoId>,
    ) -> AppResult<ForgeApproval> {
        let mut prs = Vec::new();
        for (pair, repo) in mapped {
            match self.open_one(ctx, task, *pair, repo, links).await? {
                Step::Opened(pr) => prs.push(pr),
                Step::Empty => local.push(repo.repo),
                Step::Stop(outcome) => return Ok(ForgeApproval::Stop(outcome)),
            }
        }
        Ok(ForgeApproval::Opened { prs, local })
    }

    async fn open_one(
        &self,
        ctx: &Ctx,
        task: &Task,
        (review, paths): Pair<'_>,
        repo: &MappedRepo,
        links: &[ForgeLink],
    ) -> AppResult<Step> {
        let existing = links.iter().find(|item| {
            item.repo() == repo.repo && matches!(item.kind(), ForgeLinkKind::PullRequest { .. })
        });
        if let Some(link) = existing.filter(|item| item.state() == PrState::Merged) {
            return Err(AppError::Validation(format!(
                "pull request #{} is already merged",
                link.number()
            )));
        }
        let open = existing.filter(|item| item.state() == PrState::Open);
        if open.is_none()
            && review.review.commits_ahead == 0
            && review.review.uncommitted_files == 0
        {
            return Ok(Step::Empty);
        }
        let sha = match self.publish(ctx, task, (review, paths), repo, open).await? {
            Ok(sha) => sha,
            Err(step) => return Ok(step),
        };
        let link = match open {
            Some(link) => self.after_push(link, &sha).await?,
            None => self.open_pr(ctx, task, review, repo, links, &sha).await?,
        };
        Ok(Step::Opened(opened(&link, review)))
    }

    /// Commits dirty work in the agent worktree through the same path the merge queue uses.
    async fn commit_pending(
        &self,
        task: &Task,
        review: &RepoReview,
        paths: &ResolvedWorktree,
    ) -> AppResult<Option<ApproveOutcome>> {
        if review.review.uncommitted_files == 0 {
            return Ok(None);
        }
        let message = format!(
            "{}\n\nWork from {}.",
            task.title().as_str(),
            review.review.branch
        );
        let outcome = self
            .deps
            .workspace
            .merge_candidate(
                &paths.repo,
                &paths.worktree,
                &review.review.target,
                &message,
            )
            .await?;
        Ok(match outcome {
            CandidateOutcome::Conflicts { files } => Some(ApproveOutcome::Conflicts {
                repos: vec![RepoFiles {
                    repo: review.repo,
                    repo_name: review.repo_name.clone(),
                    files,
                }],
            }),
            _ => None,
        })
    }

    async fn push(
        &self,
        ctx: &Ctx,
        task: &Task,
        review: &RepoReview,
        paths: &ResolvedWorktree,
        repo: &MappedRepo,
    ) -> AppResult<PushOutcome> {
        let remote = push_url(&ctx.auth.api_base, &repo.slug);
        let auth = ctx.push_auth();
        let branch = &review.review.branch;
        match task.hand_in(repo.repo) {
            Some(point) => {
                self.deps
                    .workspace
                    .push_commit(&paths.repo, &point.commit, branch, &remote, Some(&auth))
                    .await
            }
            None => {
                self.deps
                    .workspace
                    .push_branch(&paths.repo, &paths.worktree, branch, &remote, Some(&auth))
                    .await
            }
        }
    }

    async fn push_refused(
        &self,
        ctx: &Ctx,
        task: &Task,
        review: &RepoReview,
        repo: &MappedRepo,
        link: Option<&ForgeLink>,
        reason: &str,
    ) -> AppResult<Step> {
        let reason = ctx.scrub(reason);
        if let Some(link) = link {
            let text = format!("push refused: {reason}");
            self.update_link(link, |fields| fields.blocked = Some(text))
                .await?;
        }
        let body = format!(
            "Pushing {} for task \"{}\" was refused by the forge: {reason}. The task stays in Review.",
            review.review.branch,
            task.title().as_str()
        );
        self.tell(ctx, &body).await?;
        Ok(Step::Stop(ApproveOutcome::Partial {
            merged: Vec::new(),
            stopped: RepoFiles {
                repo: repo.repo,
                repo_name: review.repo_name.clone(),
                files: Vec::new(),
            },
            reason: format!("push rejected: {reason}"),
        }))
    }

    /// Commits pending work and pushes the branch; `Err` carries the step that ends the approve.
    pub(super) async fn publish(
        &self,
        ctx: &Ctx,
        task: &Task,
        (review, paths): Pair<'_>,
        repo: &MappedRepo,
        open: Option<&ForgeLink>,
    ) -> AppResult<Result<String, Step>> {
        if let Some(stop) = self.commit_pending(task, review, paths).await? {
            return Ok(Err(Step::Stop(stop)));
        }
        match self.push(ctx, task, review, paths, repo).await? {
            PushOutcome::Pushed { sha } => Ok(Ok(sha)),
            PushOutcome::Rejected { reason } => Ok(Err(self
                .push_refused(ctx, task, review, repo, open, &reason)
                .await?)),
        }
    }

    async fn after_push(&self, link: &ForgeLink, sha: &str) -> AppResult<ForgeLink> {
        let ForgeLinkKind::PullRequest { branch, .. } = link.kind() else {
            return Ok(link.clone());
        };
        self.retarget_pr(link, branch, sha).await
    }
}

fn opened(link: &ForgeLink, review: &RepoReview) -> OpenedPr {
    OpenedPr {
        repo: review.repo,
        repo_name: review.repo_name.clone(),
        number: link.number(),
        url: link.url().to_owned(),
    }
}
