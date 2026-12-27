//! Disk scan → classified cached report.

use super::StorageService;
use super::classify::{classify_nodes, sum_classes};
use crate::AppResult;
use kas_domain::{Project, ProjectId, StorageReport};

pub(super) async fn scan_project(
    service: &StorageService,
    project_id: ProjectId,
) -> AppResult<StorageReport> {
    let project = service.load_project(project_id).await?;
    let zone = super::resolve_zone(&project);
    let legacy = service.legacy_dir(project_id);
    let legacy = legacy.exists().then_some(legacy);
    let branches = repo_branches(&project);
    let mut snapshot = service
        .deps
        .scanner
        .scan(&zone, legacy.as_deref(), &branches)
        .await?;
    let run_logs = crate::services::lock(&service.run_logs).clone();
    super::command_logs::append_command_log_nodes(
        run_logs.as_ref(),
        project_id,
        &mut snapshot.items,
    );
    let (volume_free_bytes, volume_total_bytes) = volume_bytes(
        service,
        &project,
        snapshot.volume_free_bytes,
        snapshot.volume_total_bytes,
    )
    .await;
    let agents = service.deps.agents.list_all_by_project(project_id).await?;
    let now = service.now();
    let items = classify_nodes(service, &project, snapshot.items, &agents, now).await?;
    let (total_bytes, free_bytes, auto_bytes, keep_bytes) = sum_classes(&items);
    Ok(StorageReport {
        project: project_id,
        root: zone,
        total_bytes,
        free_bytes,
        auto_bytes,
        keep_bytes,
        items,
        scanned_at: now,
        volume_free_bytes,
        volume_total_bytes,
        scanning: false,
    })
}

fn repo_branches(project: &Project) -> Vec<crate::ports::RepoDefaultBranch> {
    project
        .repos()
        .iter()
        .map(|repo| crate::ports::RepoDefaultBranch {
            repo_path: repo.path().to_path_buf(),
            default_branch: repo.default_branch().to_owned(),
        })
        .collect()
}

/// Keep snapshot volume bytes when the probe reported them; otherwise sample the disk-check path.
async fn volume_bytes(
    service: &StorageService,
    project: &Project,
    free: u64,
    total: u64,
) -> (u64, u64) {
    if total > 0 {
        return (free, total);
    }
    service
        .deps
        .scanner
        .volume_space(&super::disk::sample_path(project))
        .await
}
