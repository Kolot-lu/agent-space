//! Cleanup permission rules and the automatic job.

use super::StorageService;
use crate::ports::WorktreeRemoval;
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{
    AUTO_REMOVE_AFTER, Actor, CleanupOutcome, CleanupRequest, KeepReason, ProjectId, StorageClass,
    StorageItem, StorageItemKind,
};

pub(super) async fn run_cleanup(
    service: &StorageService,
    project: ProjectId,
    request: CleanupRequest,
    by: Actor,
    confirmed: bool,
) -> AppResult<CleanupOutcome> {
    let report = match service.cached(project) {
        Some(report) if !report.scanning => report,
        _ => service.scan_now(project).await?,
    };
    let selected = select_items(&report.items, &request);
    let mut outcome = CleanupOutcome::default();
    let mut pass = CleanupPass {
        service,
        project,
        zone: &report.root,
        request: &request,
        by,
        confirmed,
        outcome: &mut outcome,
    };
    let (processed, first_err) = apply_selected(&mut pass, &selected).await;
    let _ = service.scan_now(project).await;
    finish_cleanup(processed, first_err, outcome)
}

pub(super) async fn run_auto(
    service: &StorageService,
    project: ProjectId,
) -> AppResult<CleanupOutcome> {
    let report = match service.cached_fresh(project) {
        Some(report) => report,
        None => service.scan_now(project).await?,
    };
    let now = service.now();
    let due = due_auto_items(&report.items, now);
    let mut outcome = CleanupOutcome::default();
    let mut pass = CleanupPass {
        service,
        project,
        zone: &report.root,
        request: &CleanupRequest::AllFreeAndAuto,
        by: Actor::User,
        confirmed: true,
        outcome: &mut outcome,
    };
    let (processed, first_err) = remove_due(&mut pass, &due).await;
    let _ = service.scan_now(project).await;
    finish_cleanup(processed, first_err, outcome)
}

async fn apply_selected(
    pass: &mut CleanupPass<'_>,
    selected: &[StorageItem],
) -> (usize, Option<AppError>) {
    let mut first_err = None;
    let mut processed = 0_usize;
    for item in selected {
        match apply_one(pass, item).await {
            Ok(()) => processed = processed.saturating_add(1),
            Err(err) => {
                log_item_failure(pass.project, item, &err, "storage cleanup item failed");
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }
    (processed, first_err)
}

async fn remove_due(pass: &mut CleanupPass<'_>, due: &[StorageItem]) -> (usize, Option<AppError>) {
    let mut first_err = None;
    let mut processed = 0_usize;
    for item in due {
        match remove_item(pass, item, "auto").await {
            Ok(()) => processed = processed.saturating_add(1),
            Err(err) => {
                log_item_failure(pass.project, item, &err, "storage auto cleanup item failed");
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }
    (processed, first_err)
}

fn log_item_failure(project: ProjectId, item: &StorageItem, err: &AppError, message: &str) {
    tracing::warn!(
        project = %project,
        item = %item.rel_path,
        %err,
        "{message}"
    );
}

fn finish_cleanup(
    processed: usize,
    first_err: Option<AppError>,
    outcome: CleanupOutcome,
) -> AppResult<CleanupOutcome> {
    if processed == 0
        && let Some(err) = first_err
    {
        return Err(err);
    }
    Ok(outcome)
}

fn select_items(items: &[StorageItem], request: &CleanupRequest) -> Vec<StorageItem> {
    match request {
        CleanupRequest::Item(id) => flatten(items)
            .into_iter()
            .filter(|item| item.id == *id)
            .collect(),
        CleanupRequest::AllFree => {
            select_roots(items, |item| matches!(item.class, StorageClass::Free))
        }
        CleanupRequest::AllFreeAndAuto => select_roots(items, |item| {
            matches!(item.class, StorageClass::Free | StorageClass::Auto { .. })
        }),
    }
}

fn select_roots(
    items: &[StorageItem],
    pred: impl Fn(&StorageItem) -> bool + Copy,
) -> Vec<StorageItem> {
    let mut out = Vec::new();
    for item in items {
        if pred(item) {
            out.push(item.clone());
            continue;
        }
        out.extend(select_roots(&item.children, pred));
    }
    out
}

fn due_auto_items(items: &[StorageItem], now: time::OffsetDateTime) -> Vec<StorageItem> {
    select_roots(items, |item| is_due_auto(item, now))
}

fn is_due_auto(item: &StorageItem, now: time::OffsetDateTime) -> bool {
    let due_auto = matches!(
        item.class,
        StorageClass::Auto { since } if now - since >= AUTO_REMOVE_AFTER
    );
    let due_artifact = item.kind == StorageItemKind::Artifact
        && matches!(item.class, StorageClass::Free)
        && now - item.modified_at >= kas_domain::ARTIFACT_FREE_AFTER;
    due_auto || due_artifact
}

fn flatten(items: &[StorageItem]) -> Vec<StorageItem> {
    let mut out = Vec::new();
    for item in items {
        out.push(item.clone());
        out.extend(flatten(&item.children));
    }
    out
}

struct CleanupPass<'a> {
    service: &'a StorageService,
    project: ProjectId,
    zone: &'a std::path::Path,
    request: &'a CleanupRequest,
    by: Actor,
    confirmed: bool,
    outcome: &'a mut CleanupOutcome,
}

async fn apply_one(pass: &mut CleanupPass<'_>, item: &StorageItem) -> AppResult<()> {
    match (&item.class, pass.by) {
        (StorageClass::Free | StorageClass::Auto { .. }, _) => {
            remove_item(pass, item, actor_label(pass.by)).await
        }
        (StorageClass::Keep { .. }, Actor::Agent(id)) => {
            pass.service
                .deps
                .marks
                .request_approval(pass.project, &item.rel_path, id)
                .await?;
            pass.outcome.needs_approval.push(item.id);
            pass.service.deps.bus.publish(AppEvent::StorageChanged {
                project: pass.project,
            });
            Ok(())
        }
        (StorageClass::Keep { reason }, Actor::User) => user_keep(pass, item, *reason).await,
    }
}

async fn user_keep(
    pass: &mut CleanupPass<'_>,
    item: &StorageItem,
    reason: KeepReason,
) -> AppResult<()> {
    if !matches!(pass.request, CleanupRequest::Item(_)) {
        pass.outcome.kept.push((item.id, reason));
        return Ok(());
    }
    if matches!(reason, KeepReason::Uncommitted | KeepReason::Unmerged) && !pass.confirmed {
        return Err(AppError::Validation(
            "removing a dirty or unmerged worktree requires confirmation".into(),
        ));
    }
    remove_item(pass, item, "user").await
}

async fn remove_item(pass: &mut CleanupPass<'_>, item: &StorageItem, actor: &str) -> AppResult<()> {
    let freed = if item.kind == StorageItemKind::Worktree {
        match pass
            .service
            .deps
            .workspace
            .remove_worktree(pass.zone, &abs_for(pass, item))
            .await?
        {
            WorktreeRemoval::Removed => item.bytes,
            WorktreeRemoval::KeptWithChanges => {
                if let StorageClass::Keep { reason } = item.class {
                    pass.outcome.kept.push((item.id, reason));
                } else {
                    pass.outcome.kept.push((item.id, KeepReason::Uncommitted));
                }
                return Ok(());
            }
        }
    } else {
        if item.kind == StorageItemKind::Cache {
            require_build_output(pass, item).await?;
        }
        let target = pass
            .zone
            .join(item.rel_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        pass.service
            .deps
            .scanner
            .remove_under(pass.zone, &target)
            .await?
    };
    tracing::info!(
        project = %pass.project,
        item = %item.rel_path,
        bytes = freed,
        actor,
        "removed storage item"
    );
    pass.service
        .deps
        .marks
        .remove(pass.project, &item.rel_path)
        .await?;
    pass.outcome.removed.push(item.id);
    pass.outcome.freed_bytes = pass.outcome.freed_bytes.saturating_add(freed);
    pass.service.deps.bus.publish(AppEvent::StorageChanged {
        project: pass.project,
    });
    Ok(())
}

/// The scan can be old: git is asked again right before a cache folder is deleted.
async fn require_build_output(pass: &CleanupPass<'_>, item: &StorageItem) -> AppResult<()> {
    let dir = abs_for(pass, item);
    // Both `worktrees/<agent>/<repo>/…` and `legacy/<agent>/<repo>/…`.
    let parts = item.rel_path.split('/').count().saturating_sub(3);
    let worktree = dir.ancestors().nth(parts);
    if let Some(worktree) = worktree
        && pass
            .service
            .deps
            .scanner
            .is_build_output(worktree, &dir)
            .await
    {
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "`{}` was not deleted: git no longer calls it build output (it is not ignored, holds \
         tracked files or an .env file, or git could not be asked)",
        item.rel_path
    )))
}

fn abs_for(pass: &CleanupPass<'_>, item: &StorageItem) -> std::path::PathBuf {
    if let Some(rest) = item.rel_path.strip_prefix("legacy/") {
        return pass.service.legacy_dir(pass.project).join(rest);
    }
    pass.zone.join(&item.rel_path)
}

fn actor_label(by: Actor) -> &'static str {
    match by {
        Actor::User => "user",
        Actor::Agent(_) => "agent",
    }
}
