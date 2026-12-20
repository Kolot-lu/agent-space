//! Background refresh of queued module summaries while the load gate allows it.

use kas_app::services::MemoryService;
use kas_app::{AppError, BackgroundGate, ResourceGovernor};
use kas_domain::ProjectId;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

const PAUSE_RETRY: Duration = Duration::from_secs(2);
const FAIL_WAIT_START: Duration = Duration::from_secs(5);
const FAIL_WAIT_CAP: Duration = Duration::from_mins(5);
/// Transient failures are re-queued this many times after the first attempt.
const MAX_TRANSIENT_RETRIES: u8 = 3;

/// Starts the summary loop. Jobs run one at a time while the background gate is `run`.
pub(crate) fn spawn_summary_jobs(memory: Arc<MemoryService>, governor: Arc<ResourceGovernor>) {
    spawn_summary_jobs_with(
        memory,
        governor,
        PAUSE_RETRY,
        FAIL_WAIT_START,
        FAIL_WAIT_CAP,
    );
}

/// Same loop with explicit wait knobs for tests.
pub(crate) fn spawn_summary_jobs_with(
    memory: Arc<MemoryService>,
    governor: Arc<ResourceGovernor>,
    pause_retry: Duration,
    fail_wait: Duration,
    fail_cap: Duration,
) {
    tokio::spawn(run_summary_jobs(
        memory,
        governor,
        pause_retry,
        fail_wait,
        fail_cap,
    ));
}

async fn run_summary_jobs(
    memory: Arc<MemoryService>,
    governor: Arc<ResourceGovernor>,
    pause_retry: Duration,
    fail_wait: Duration,
    fail_cap: Duration,
) {
    let mut fail_wait_now = fail_wait;
    let mut attempts = HashMap::new();
    loop {
        if !gate_allows(governor.as_ref()) {
            tokio::time::sleep(pause_retry).await;
            continue;
        }
        let Some((project, path)) = memory.take_summary_job() else {
            wait_for_job(&memory, pause_retry).await;
            continue;
        };
        match memory.refresh_summary(project, &path).await {
            Ok(_) => {
                attempts.remove(&(project, path));
                fail_wait_now = fail_wait;
            }
            Err(err) => {
                handle_failure(&memory, &mut attempts, project, path, &err, fail_wait_now).await;
                if !is_permanent(&err) {
                    fail_wait_now = fail_wait_now.saturating_mul(2).min(fail_cap);
                }
            }
        }
    }
}

async fn handle_failure(
    memory: &MemoryService,
    attempts: &mut HashMap<(ProjectId, String), u8>,
    project: ProjectId,
    path: String,
    err: &AppError,
    wait: Duration,
) {
    if is_permanent(err) {
        attempts.remove(&(project, path.clone()));
        tracing::warn!(
            project = %project,
            path = %path,
            error = %err,
            "summary refresh dropped after a permanent error"
        );
        return;
    }
    let tries = attempts.entry((project, path.clone())).or_insert(0);
    *tries = tries.saturating_add(1);
    if *tries > MAX_TRANSIENT_RETRIES {
        attempts.remove(&(project, path.clone()));
        tracing::warn!(
            project = %project,
            path = %path,
            error = %err,
            "summary refresh dropped after repeated failures"
        );
        return;
    }
    tracing::warn!(
        project = %project,
        path = %path,
        error = %err,
        "summary refresh failed"
    );
    memory.request_summary(project, &path);
    tokio::time::sleep(wait).await;
}

fn is_permanent(err: &AppError) -> bool {
    matches!(
        err,
        AppError::NotFound { .. }
            | AppError::Domain(_)
            | AppError::Validation(_)
            | AppError::AlreadyExists { .. }
    )
}

fn gate_allows(governor: &ResourceGovernor) -> bool {
    if matches!(governor.background(), BackgroundGate::Run { .. }) {
        return true;
    }
    if let BackgroundGate::Paused { reason } = governor.background() {
        tracing::debug!(?reason, "summary job paused");
    }
    false
}

async fn wait_for_job(memory: &MemoryService, idle: Duration) {
    let notified = memory.wait_summary_job();
    tokio::pin!(notified);
    tokio::select! {
        () = &mut notified => {}
        () = tokio::time::sleep(idle) => {}
    }
}

#[cfg(test)]
mod tests;
