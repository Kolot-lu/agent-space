//! Background refresh of every project's code map.

use kas_app::services::{IndexReport, MemoryService};
use kas_app::{AppEvent, Deps, EventStream};
use kas_domain::ProjectId;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

const STARTUP_DELAY: Duration = Duration::from_secs(30);
const REFRESH_INTERVAL: Duration = Duration::from_mins(10);

/// Starts the memory refresh loop with the production delays.
pub(crate) fn spawn_memory_jobs(memory: Arc<MemoryService>, deps: Deps) {
    spawn_memory_jobs_with(memory, deps, STARTUP_DELAY, REFRESH_INTERVAL);
}

/// Starts one task that refreshes every project after `startup_delay`, then every
/// `interval`, and refreshes a single project when it is saved.
pub(crate) fn spawn_memory_jobs_with(
    memory: Arc<MemoryService>,
    deps: Deps,
    startup_delay: Duration,
    interval: Duration,
) {
    tokio::spawn(run_memory_jobs(memory, deps, startup_delay, interval));
}

async fn run_memory_jobs(
    memory: Arc<MemoryService>,
    deps: Deps,
    startup_delay: Duration,
    interval: Duration,
) {
    let mut stream = deps.bus.subscribe();
    wait_for_startup(&memory, stream.as_mut(), startup_delay).await;
    refresh_all(&memory, &deps).await;
    let mut ticker = tokio::time::interval_at(tokio::time::Instant::now() + interval, interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = ticker.tick() => refresh_all(&memory, &deps).await,
            event = EventStream::next(stream.as_mut()) => {
                if !refresh_saved(&memory, stream.as_mut(), event).await {
                    ticker_only(&memory, &deps, &mut ticker).await;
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

async fn ticker_only(memory: &MemoryService, deps: &Deps, ticker: &mut tokio::time::Interval) {
    loop {
        ticker.tick().await;
        refresh_all(memory, deps).await;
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

async fn refresh_all(memory: &MemoryService, deps: &Deps) {
    let projects = match deps.projects.list().await {
        Ok(projects) => projects,
        Err(err) => {
            tracing::warn!(error = %err, "memory index refresh could not list projects");
            return;
        }
    };
    for project in projects {
        refresh_one(memory, project.id()).await;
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
        symbols = report.symbols,
        took_ms = report.took_ms,
        "memory index refreshed"
    );
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::spawn_memory_jobs_with;
    use kas_app::services::MemoryService;
    use kas_app::testing::{MemoryFakes, rejecting_memory_deps};
    use kas_app::{AppEvent, BroadcastEventBus};
    use kas_domain::test_support::abs_path;
    use kas_domain::{
        BlobHash, FileIndex, Language, Project, ProjectId, ProjectName, Repo, RepoId, RepoName,
        Symbol, SymbolKind,
    };
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use time::OffsetDateTime;

    #[tokio::test]
    async fn job_indexes_a_project_and_refreshes_on_save() {
        let bus = BroadcastEventBus::shared(32);
        let deps = rejecting_memory_deps(Arc::clone(&bus));
        let fakes = MemoryFakes::new();
        let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
        let project = save_project_with_repo(&deps).await;
        seed_file(&fakes, "src/lib.rs", 1, "alpha", &[("src/lib.rs", 1)]);

        spawn_memory_jobs_with(
            Arc::clone(&memory),
            deps.clone(),
            Duration::from_millis(15),
            Duration::from_secs(30),
        );

        wait_until_files(&memory, project, 1).await;
        seed_file(
            &fakes,
            "src/extra.rs",
            2,
            "beta",
            &[("src/lib.rs", 1), ("src/extra.rs", 2)],
        );
        let saved = deps
            .projects
            .get(project)
            .await
            .expect("load")
            .expect("project");
        bus.publish(AppEvent::ProjectSaved { project: saved });
        wait_until_files(&memory, project, 2).await;
    }

    async fn wait_until_files(memory: &MemoryService, project: ProjectId, files: u64) {
        let started = Instant::now();
        loop {
            let status = memory.status(project).await.expect("status");
            if status.files == files {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(2),
                "timed out waiting for {files} indexed files, got {}",
                status.files
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn save_project_with_repo(deps: &kas_app::Deps) -> ProjectId {
        let id = ProjectId::from_uuid(deps.ids.next_uuid());
        let mut project = Project::new(
            id,
            ProjectName::new("MemoryJob").expect("name"),
            OffsetDateTime::UNIX_EPOCH,
        );
        let root = abs_path("memory-job-repo");
        project.set_root(root.clone()).expect("root");
        let repo = Repo::new(
            RepoId::from_uuid(deps.ids.next_uuid()),
            id,
            RepoName::new("main").expect("repo"),
            root,
            "main".into(),
            None,
            Vec::new(),
        )
        .expect("repo");
        project.set_repos(vec![repo]).expect("repos");
        deps.projects.save(&project).await.expect("save");
        id
    }

    fn seed_file(fakes: &MemoryFakes, path: &str, tag: u8, name: &str, tracked: &[(&str, u8)]) {
        let hash = blob(tag);
        fakes.indexer.insert(sample_file(path, hash.clone(), name));
        fakes.files.set_content(path, format!("fn {name}() {{}}"));
        fakes.files.set_tracked(
            tracked
                .iter()
                .map(|(tracked_path, tracked_tag)| ((*tracked_path).to_owned(), blob(*tracked_tag)))
                .collect(),
        );
    }

    fn sample_file(path: &str, hash: BlobHash, name: &str) -> FileIndex {
        FileIndex {
            path: path.to_owned(),
            blob: hash,
            language: Language::Rust,
            symbols: vec![Symbol {
                name: name.to_owned(),
                qualified: name.to_owned(),
                kind: SymbolKind::Function,
                path: path.to_owned(),
                line_start: 1,
                line_end: 2,
                signature: format!("fn {name}()"),
                doc: None,
                body: String::new(),
                rank: 0.0,
            }],
            references: Vec::new(),
        }
    }

    fn blob(tag: u8) -> BlobHash {
        BlobHash::new(format!("{tag:02x}").repeat(20)).expect("blob")
    }
}
