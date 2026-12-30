//! Run configured merge checks on a scratch checkout.

use super::outcome;
use super::service::MergeQueueService;
use super::worker::{cancelled, checkout_paths, set_step};
use crate::services::storage::resolve_zone;
use crate::{AppResult, RunCommandRequest};
use kas_domain::{CommandStatus, MergeCheck, MergeEntry, MergeFailure, MergeStep, WaitMode};
use std::path::{Path, PathBuf};

pub(super) async fn checkout(
    service: &MergeQueueService,
    entry: &MergeEntry,
    commit: &str,
) -> AppResult<PathBuf> {
    let project = crate::services::lookup::load_project(&service.deps, entry.project()).await?;
    let zone = resolve_zone(&project);
    let paths = checkout_paths(service, entry).await?;
    service
        .deps
        .workspace
        .checkout_scratch(&zone, &paths.0, entry.repo_name(), commit)
        .await
}

pub(super) async fn run_checks(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    scratch: &Path,
) -> AppResult<bool> {
    let checks = repo_checks(service, entry).await?;
    let total = u32::try_from(checks.len()).unwrap_or(u32::MAX);
    if !set_step(
        service,
        entry,
        MergeStep::Checking {
            done: 0,
            total,
            run: None,
        },
    )
    .await?
    {
        return Ok(false);
    }
    for (index, check) in checks.iter().enumerate() {
        if !run_one(service, entry, scratch, check, index, total).await? {
            return Ok(false);
        }
    }
    Ok(true)
}

async fn run_one(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    scratch: &Path,
    check: &MergeCheck,
    index: usize,
    total: u32,
) -> AppResult<bool> {
    if cancelled(service, entry).await? {
        return Ok(false);
    }
    let run = service
        .commands
        .run(RunCommandRequest {
            project: entry.project(),
            agent: None,
            argv: check.argv().to_vec(),
            cwd: Some(scratch.to_path_buf()),
            class: None,
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: crate::ResolvedSecrets::empty(),
            task: Some(entry.task()),
            description: Some(format!("Merge check for {}", entry.branch())),
        })
        .await?;
    let done = u32::try_from(index).unwrap_or(u32::MAX);
    if !set_step(
        service,
        entry,
        MergeStep::Checking {
            done,
            total,
            run: Some(run.id()),
        },
    )
    .await?
    {
        service.stop_run(entry.project(), run.id()).await?;
        return Ok(false);
    }
    let finished = service.commands.wait_finished(run.id()).await?;
    *entry = service.reload(entry.id()).await?;
    if matches!(entry.step(), MergeStep::Cancelled) {
        return Ok(false);
    }
    if !matches!(finished.status(), CommandStatus::Exited { code: 0 }) {
        let reason = MergeFailure::CheckFailed {
            check: check.name().to_owned(),
            run: run.id(),
        };
        outcome::send_back(service, entry, reason).await?;
        return Ok(false);
    }
    set_step(
        service,
        entry,
        MergeStep::Checking {
            done: done.saturating_add(1),
            total,
            run: None,
        },
    )
    .await
}

async fn repo_checks(
    service: &MergeQueueService,
    entry: &MergeEntry,
) -> AppResult<Vec<MergeCheck>> {
    let project = crate::services::lookup::load_project(&service.deps, entry.project()).await?;
    Ok(project
        .repos()
        .iter()
        .find(|repo| repo.id() == entry.repo())
        .map_or_default(|repo| repo.merge_checks().to_vec()))
}
