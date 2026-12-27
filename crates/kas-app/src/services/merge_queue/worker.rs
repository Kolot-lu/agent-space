//! Per-repo worker: candidate, checks, advance.

use super::checks;
use super::outcome;
use super::service::MergeQueueService;
use crate::services::agent_worktree::{
    CheckoutResolution, ResolvedWorktree, resolve_agent_checkouts,
};
use crate::{AdvanceOutcome, AppResult, CandidateOutcome};
use kas_domain::{MAX_ADVANCE_ATTEMPTS, MergeEntry, MergeFailure, MergeStep, ProjectId, RepoId};
use std::path::PathBuf;
use std::sync::Arc;

/// Processes queued entries for one repo until none remain.
pub(super) async fn run_repo(service: Arc<MergeQueueService>, project: ProjectId, repo: RepoId) {
    loop {
        let next = match service.oldest_queued(project, repo).await {
            Ok(entry) => entry,
            Err(err) => {
                tracing::warn!(%err, "merge queue list failed");
                break;
            }
        };
        let Some(entry) = next else {
            break;
        };
        if let Err(err) = process_entry(&service, entry).await {
            tracing::warn!(%err, "merge queue entry failed");
        }
    }
}

async fn process_entry(service: &MergeQueueService, mut entry: MergeEntry) -> AppResult<()> {
    if cancelled(service, &entry).await? {
        return Ok(());
    }
    if !set_step(service, &mut entry, MergeStep::Updating).await? {
        return Ok(());
    }
    let candidate = build_candidate(service, &entry).await;
    if cancelled(service, &entry).await? {
        return Ok(());
    }
    match candidate {
        Ok(CandidateOutcome::NothingToMerge) => {
            finish_merged(service, &mut entry, None).await?;
        }
        Ok(CandidateOutcome::Conflicts { files }) => {
            outcome::send_back(service, &mut entry, MergeFailure::Conflicts { files }).await?;
        }
        Ok(CandidateOutcome::Ready {
            commit,
            target_head,
        }) => {
            run_checks_and_advance(service, &mut entry, &commit, &target_head).await?;
        }
        Err(err) => block(service, &mut entry, err.to_string()).await?,
    }
    Ok(())
}

async fn run_checks_and_advance(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    commit: &str,
    target_head: &str,
) -> AppResult<()> {
    let scratch = match checks::checkout(service, entry, commit).await {
        Ok(path) => path,
        Err(err) => return block(service, entry, err.to_string()).await,
    };
    if !checks::run_checks(service, entry, &scratch).await? {
        return Ok(());
    }
    advance(service, entry, target_head, commit).await
}

async fn build_candidate(
    service: &MergeQueueService,
    entry: &MergeEntry,
) -> AppResult<CandidateOutcome> {
    let paths = checkout(service, entry).await?;
    let task = load_task(service, entry).await?;
    let message = format!(
        "{}\n\nMerged from {}.",
        task.title().as_str(),
        entry.branch()
    );
    let workspace = &service.deps.workspace;
    let Some(point) = task.hand_in(entry.repo()) else {
        return workspace
            .merge_candidate(&paths.repo, &paths.worktree, entry.target(), &message)
            .await;
    };
    crate::services::hand_in::require_present(&service.deps, &paths, point).await?;
    crate::services::hand_in::require_unchanged(&service.deps, &task, &paths, point).await?;
    workspace
        .candidate_commit(&paths.repo, &point.commit, entry.target(), &message)
        .await
}

async fn advance(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    expected: &str,
    commit: &str,
) -> AppResult<()> {
    if !set_step(service, entry, MergeStep::Advancing).await? {
        return Ok(());
    }
    if cancelled(service, entry).await? {
        return Ok(());
    }
    let paths = checkout_paths(service, entry).await?;
    let advanced = service
        .deps
        .workspace
        .advance_target(&paths.0, entry.target(), expected, commit)
        .await;
    if cancelled(service, entry).await? {
        return Ok(());
    }
    match advanced {
        Ok(AdvanceOutcome::Advanced) => {
            finish_merged(service, entry, Some(commit.to_owned())).await
        }
        Ok(AdvanceOutcome::TargetDirty { files }) => {
            outcome::block_entry(service, entry, MergeFailure::TargetDirty { files }).await
        }
        Ok(AdvanceOutcome::TargetMoved) => retry_or_block(service, entry).await,
        Err(err) => block(service, entry, err.to_string()).await,
    }
}

async fn retry_or_block(service: &MergeQueueService, entry: &mut MergeEntry) -> AppResult<()> {
    let now = service.now();
    if !super::persist::write_entry(service, entry, |entry| {
        entry.record_attempt(now);
        Ok(())
    })
    .await?
    {
        return Ok(());
    }
    if entry.attempts() >= MAX_ADVANCE_ATTEMPTS {
        return outcome::block_entry(service, entry, MergeFailure::TargetMoving).await;
    }
    let head = head_time(service, entry).await?;
    let _ = super::persist::write_entry(service, entry, |entry| {
        entry.advance_to(MergeStep::Queued, now)?;
        entry.set_queued_at(head, now);
        Ok(())
    })
    .await?;
    Ok(())
}

async fn head_time(
    service: &MergeQueueService,
    entry: &MergeEntry,
) -> AppResult<time::OffsetDateTime> {
    let oldest = service
        .entries
        .list_project(entry.project())
        .await?
        .into_iter()
        .filter(|item| {
            item.repo() == entry.repo()
                && item.id() != entry.id()
                && matches!(item.step(), MergeStep::Queued)
        })
        .map(|item| item.queued_at())
        .min();
    Ok(match oldest {
        Some(at) => at.saturating_sub(time::Duration::nanoseconds(1)),
        None => entry.queued_at(),
    })
}

async fn finish_merged(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    commit: Option<String>,
) -> AppResult<()> {
    if !set_step(service, entry, MergeStep::Merged { commit }).await? {
        return Ok(());
    }
    outcome::maybe_complete_task(service, entry).await
}

async fn block(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    message: String,
) -> AppResult<()> {
    outcome::block_entry(service, entry, MergeFailure::Error { message }).await
}

pub(super) async fn set_step(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    step: MergeStep,
) -> AppResult<bool> {
    super::persist::write_entry(service, entry, |entry| {
        entry.advance_to(step, service.now())?;
        Ok(())
    })
    .await
}

pub(super) async fn cancelled(service: &MergeQueueService, entry: &MergeEntry) -> AppResult<bool> {
    let current = service.reload(entry.id()).await?;
    Ok(matches!(current.step(), MergeStep::Cancelled))
}

pub(super) async fn checkout_paths(
    service: &MergeQueueService,
    entry: &MergeEntry,
) -> AppResult<(PathBuf, PathBuf)> {
    let found = checkout(service, entry).await?;
    Ok((found.repo, found.worktree))
}

async fn checkout(service: &MergeQueueService, entry: &MergeEntry) -> AppResult<ResolvedWorktree> {
    let task = load_task(service, entry).await?;
    match resolve_agent_checkouts(&service.deps, &task).await? {
        CheckoutResolution::Worktrees { checkouts, .. } => checkouts
            .into_iter()
            .find(|item| item.repo_id == entry.repo())
            .ok_or_else(|| {
                crate::AppError::Validation("workspace changed, reload the review".into())
            }),
        _ => Err(crate::AppError::Validation(
            "assignee has no worktree to merge".into(),
        )),
    }
}

async fn load_task(service: &MergeQueueService, entry: &MergeEntry) -> AppResult<kas_domain::Task> {
    service.load_task(entry.task()).await
}
