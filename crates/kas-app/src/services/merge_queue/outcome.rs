//! Task result after a merge-queue entry finishes.

use super::service::MergeQueueService;
use crate::services::agent_worktree::{CheckoutResolution, resolve_agent_checkouts};
use crate::services::review::RepoMerge;
use crate::{AppResult, ProjectScope};
use kas_domain::{MergeEntry, MergeFailure, MergeStep, TaskId};

/// Sends the task back and cancels its other active entries.
pub(super) async fn send_back(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    reason: MergeFailure,
) -> AppResult<()> {
    if !set_failure_step(
        service,
        entry,
        MergeStep::SentBack {
            reason: reason.clone(),
        },
    )
    .await?
    {
        return Ok(());
    }
    cancel_siblings(service, entry).await?;
    let comment = send_back_comment(service, entry, &reason).await?;
    let review = service.review()?;
    if let Err(err) = review
        .send_back(
            ProjectScope::Project(entry.project()),
            entry.task(),
            comment,
        )
        .await
    {
        tracing::warn!(%err, "merge queue send-back failed");
    }
    Ok(())
}

/// Blocks the entry and notifies the coordinator. The task stays in Review.
pub(super) async fn block_entry(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    reason: MergeFailure,
) -> AppResult<()> {
    if !set_failure_step(
        service,
        entry,
        MergeStep::Blocked {
            reason: reason.clone(),
        },
    )
    .await?
    {
        return Ok(());
    }
    let title = task_title(service, entry.task()).await?;
    let body = format!(
        "{title}: merge blocked in {}: {}.",
        entry.repo_name(),
        reason.summary()
    );
    note_coordinator(service, entry.project(), body).await;
    Ok(())
}

async fn set_failure_step(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    step: MergeStep,
) -> AppResult<bool> {
    super::persist::write_entry(service, entry, |entry| {
        let already = matches!(
            (entry.step(), &step),
            (MergeStep::SentBack { .. }, MergeStep::SentBack { .. })
                | (MergeStep::Blocked { .. }, MergeStep::Blocked { .. })
        );
        if already {
            return Ok(());
        }
        entry.advance_to(step, service.now())?;
        Ok(())
    })
    .await
}

async fn note_coordinator(
    service: &MergeQueueService,
    project: kas_domain::ProjectId,
    body: String,
) {
    let Ok(agents) = service.deps.agents.list_by_project(project).await else {
        return;
    };
    let Some(coordinator) = agents
        .into_iter()
        .find(|agent| agent.kind() == kas_domain::AgentKind::Coordinator)
    else {
        return;
    };
    let subject: String = body.chars().take(80).collect();
    if let Err(err) = service
        .mailbox
        .send(
            ProjectScope::Project(project),
            project,
            kas_domain::Sender::System,
            kas_domain::Recipient::Agent {
                id: coordinator.id(),
            },
            kas_domain::MessageKind::Note,
            subject,
            body,
            None,
        )
        .await
    {
        tracing::warn!(%err, "merge queue coordinator note failed");
    }
}

/// When every entry of the task is merged, approve the task.
pub(super) async fn maybe_complete_task(
    service: &MergeQueueService,
    entry: &MergeEntry,
) -> AppResult<()> {
    let current = service.reload(entry.id()).await?;
    if matches!(current.step(), MergeStep::Cancelled) {
        return Ok(());
    }
    let siblings = task_entries(service, entry).await?;
    if siblings.is_empty()
        || siblings
            .iter()
            .any(|item| !matches!(item.step(), MergeStep::Merged { .. }))
    {
        return Ok(());
    }
    let merges: Vec<RepoMerge> = siblings
        .iter()
        .map(|item| RepoMerge {
            note: None,
            repo: item.repo(),
            repo_name: item.repo_name().to_owned(),
            commit: match item.step() {
                MergeStep::Merged { commit } => commit.clone(),
                _ => None,
            },
        })
        .collect();
    sync_checkouts(service, entry).await;
    service
        .review()?
        .complete_queued(
            ProjectScope::Project(entry.project()),
            entry.task(),
            &merges,
        )
        .await
}

async fn cancel_siblings(service: &MergeQueueService, entry: &MergeEntry) -> AppResult<()> {
    for mut other in task_entries(service, entry).await? {
        if other.id() == entry.id() || other.step().is_final() {
            continue;
        }
        let running = other.clone();
        other.advance_to(MergeStep::Cancelled, service.now())?;
        service.save_step(&other).await?;
        service.kill_check(&running).await?;
    }
    Ok(())
}

async fn send_back_comment(
    service: &MergeQueueService,
    entry: &MergeEntry,
    reason: &MergeFailure,
) -> AppResult<String> {
    let mut comment = format!("Merge queue: {}: {}", entry.repo_name(), reason.summary());
    if let MergeFailure::CheckFailed { run, .. } = reason
        && let Some(digest) = service.commands.digest(*run)
    {
        comment.push('\n');
        comment.push_str(&digest);
    }
    let merged: Vec<String> = task_entries(service, entry)
        .await?
        .into_iter()
        .filter(|item| matches!(item.step(), MergeStep::Merged { .. }))
        .map(|item| item.repo_name().to_owned())
        .collect();
    if !merged.is_empty() {
        comment.push_str(" Already merged: ");
        comment.push_str(&merged.join(", "));
        comment.push('.');
    }
    Ok(comment)
}

async fn task_entries(
    service: &MergeQueueService,
    entry: &MergeEntry,
) -> AppResult<Vec<MergeEntry>> {
    Ok(service
        .entries
        .list_project(entry.project())
        .await?
        .into_iter()
        .filter(|item| item.task() == entry.task())
        .collect())
}

async fn sync_checkouts(service: &MergeQueueService, entry: &MergeEntry) {
    let Ok(task) = service.deps.tasks.get(entry.task()).await else {
        return;
    };
    let Some(task) = task else {
        return;
    };
    let Ok(CheckoutResolution::Worktrees { checkouts, .. }) =
        resolve_agent_checkouts(&service.deps, &task).await
    else {
        return;
    };
    for checkout in checkouts {
        if let Err(err) = service
            .deps
            .workspace
            .sync_worktree(&checkout.worktree, &checkout.default_branch)
            .await
        {
            tracing::warn!(%err, "merge queue worktree sync failed");
        }
    }
}

async fn task_title(service: &MergeQueueService, task: TaskId) -> AppResult<String> {
    Ok(service.load_task(task).await?.title().as_str().to_owned())
}
