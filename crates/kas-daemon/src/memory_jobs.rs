//! Background refresh of every project's code map.

use kas_app::services::{IndexReport, MemoryService};
use kas_app::{AppEvent, BackgroundGate, Deps, EventStream, ResourceGovernor};
use kas_domain::{Project, ProjectId};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

const STARTUP_DELAY: Duration = Duration::from_secs(30);
const REFRESH_INTERVAL: Duration = Duration::from_mins(10);

/// Starts the memory refresh loop with the production delays.
pub(crate) fn spawn_memory_jobs(
    memory: Arc<MemoryService>,
    deps: Deps,
    governor: Arc<ResourceGovernor>,
) {
    spawn_memory_jobs_with(memory, deps, governor, STARTUP_DELAY, REFRESH_INTERVAL);
}

/// Starts one task that refreshes every project after `startup_delay`, then every
/// `interval`, and refreshes a single project when it is saved.
pub(crate) fn spawn_memory_jobs_with(
    memory: Arc<MemoryService>,
    deps: Deps,
    governor: Arc<ResourceGovernor>,
    startup_delay: Duration,
    interval: Duration,
) {
    tokio::spawn(run_memory_jobs(
        memory,
        deps,
        governor,
        startup_delay,
        interval,
    ));
}

async fn run_memory_jobs(
    memory: Arc<MemoryService>,
    deps: Deps,
    governor: Arc<ResourceGovernor>,
    startup_delay: Duration,
    interval: Duration,
) {
    let mut stream = deps.bus.subscribe();
    wait_for_startup(&memory, stream.as_mut(), startup_delay).await;
    refresh_all(&memory, &deps, governor.as_ref()).await;
    let mut ticker = tokio::time::interval_at(tokio::time::Instant::now() + interval, interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = ticker.tick() => refresh_all(&memory, &deps, governor.as_ref()).await,
            event = EventStream::next(stream.as_mut()) => {
                if !refresh_saved(&memory, stream.as_mut(), event).await {
                    ticker_only(&memory, &deps, governor.as_ref(), &mut ticker).await;
                    return;
                }
            }
        }
    }
}

async fn wait_for_startup(
    memory: &MemoryService,
    stream: &mut dyn EventStream,
    startup_delay: Duration,
) {
    let sleep = tokio::time::sleep(startup_delay);
    tokio::pin!(sleep);
    loop {
        tokio::select! {
            () = &mut sleep => return,
            event = EventStream::next(stream) => {
                if !refresh_saved(memory, stream, event).await {
                    sleep.await;
                    return;
                }
            }
        }
    }
}

async fn ticker_only(
    memory: &MemoryService,
    deps: &Deps,
    governor: &ResourceGovernor,
    ticker: &mut tokio::time::Interval,
) {
    loop {
        ticker.tick().await;
        refresh_all(memory, deps, governor).await;
    }
}

/// Refreshes projects named by `event` and any further `ProjectSaved` already queued.
///
/// Returns `false` when the bus is closed.
async fn refresh_saved(
    memory: &MemoryService,
    stream: &mut dyn EventStream,
    event: Option<AppEvent>,
) -> bool {
    let Some(first) = event else {
        return false;
    };
    let mut pending = HashSet::new();
    collect_saved(&mut pending, first);
    if !drain_saved(stream, &mut pending).await {
        refresh_pending(memory, pending).await;
        return false;
    }
    refresh_pending(memory, pending).await;
    true
}

async fn drain_saved(stream: &mut dyn EventStream, pending: &mut HashSet<ProjectId>) -> bool {
    loop {
        match tokio::time::timeout(Duration::ZERO, EventStream::next(stream)).await {
            Ok(Some(event)) => collect_saved(pending, event),
            Ok(None) => return false,
            Err(_) => return true,
        }
    }
}

fn collect_saved(pending: &mut HashSet<ProjectId>, event: AppEvent) {
    if let AppEvent::ProjectSaved { project } = event {
        pending.insert(project.id());
    }
}

async fn refresh_pending(memory: &MemoryService, pending: HashSet<ProjectId>) {
    for project in pending {
        refresh_one(memory, project).await;
    }
}

async fn refresh_all(memory: &MemoryService, deps: &Deps, governor: &ResourceGovernor) {
    let Some(projects) =
        listed_projects(deps, "memory index refresh could not list projects").await
    else {
        return;
    };
    for project in projects {
        if !background_allows(governor, project.id()) {
            continue;
        }
        refresh_one(memory, project.id()).await;
    }
}

fn background_allows(governor: &ResourceGovernor, project: kas_domain::ProjectId) -> bool {
    match governor.background() {
        BackgroundGate::Run { .. } => true,
        BackgroundGate::Paused { reason } => {
            tracing::debug!(
                project = %project,
                ?reason,
                "memory index refresh skipped"
            );
            false
        }
    }
}

/// Lists projects, or logs `warning` and returns `None` when the repo fails.
pub(crate) async fn listed_projects(deps: &Deps, warning: &'static str) -> Option<Vec<Project>> {
    match deps.projects.list().await {
        Ok(projects) => Some(projects),
        Err(err) => {
            tracing::warn!(error = %err, "{warning}");
            None
        }
    }
}

async fn refresh_one(memory: &MemoryService, project: ProjectId) {
    match memory.refresh_index(project).await {
        Ok(report) => log_report(project, &report),
        Err(err) => tracing::warn!(
            project = %project,
            error = %err,
            "memory index refresh failed"
        ),
    }
}

fn log_report(project: ProjectId, report: &IndexReport) {
    tracing::info!(
        project = %project,
        files_indexed = report.files_indexed,
        files_removed = report.files_removed,
        files_unchanged = report.files_unchanged,
        files_failed = report.files_failed,
        symbols = report.symbols,
        took_ms = report.took_ms,
        "memory index refreshed"
    );
}

/// Saves a named project with `root` for daemon memory-job tests.
///
/// # Errors
/// Returns an error when the name or root is invalid, or the project cannot be saved.
#[cfg(test)]
pub(crate) async fn save_named_project(
    deps: &Deps,
    name: &str,
    root: &str,
) -> kas_app::AppResult<(ProjectId, Project)> {
    let id = ProjectId::from_uuid(deps.ids.next_uuid());
    let mut project = Project::new(
        id,
        kas_domain::ProjectName::new(name)
            .map_err(|err| kas_app::AppError::Validation(err.to_string()))?,
        time::OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(kas_domain::test_support::abs_path(root))
        .map_err(|err| kas_app::AppError::Validation(err.to_string()))?;
    deps.projects.save(&project).await?;
    Ok((id, project))
}

#[cfg(test)]
mod tests;
