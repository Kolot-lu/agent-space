//! Background overlap checks for every project.

use crate::memory_jobs::listed_projects;
use kas_app::{BackgroundGate, Deps, OverlapService, ResourceGovernor};
use std::sync::Arc;
use std::time::Duration;

const CHECK_INTERVAL: Duration = Duration::from_mins(2);

/// Starts the overlap-check loop. Runs only while the background gate is `run`.
pub(crate) fn spawn_overlap_jobs(
    overlap: Arc<OverlapService>,
    deps: Deps,
    governor: Arc<ResourceGovernor>,
) {
    tokio::spawn(run_overlap_jobs(overlap, deps, governor));
}

async fn run_overlap_jobs(
    overlap: Arc<OverlapService>,
    deps: Deps,
    governor: Arc<ResourceGovernor>,
) {
    loop {
        check_all(&overlap, &deps, governor.as_ref()).await;
        tokio::time::sleep(CHECK_INTERVAL).await;
    }
}

async fn check_all(overlap: &OverlapService, deps: &Deps, governor: &ResourceGovernor) {
    if !matches!(governor.background(), BackgroundGate::Run { .. }) {
        tracing::debug!("overlap check skipped; background gate paused");
        return;
    }
    let Some(projects) = listed_projects(deps, "overlap check could not list projects").await
    else {
        return;
    };
    for project in projects {
        if let Err(err) = overlap.check(project.id()).await {
            tracing::warn!(
                project = %project.id(),
                %err,
                "overlap check failed"
            );
        }
    }
}
