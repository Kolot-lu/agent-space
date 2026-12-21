#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{save_named_project, spawn_memory_jobs_with};
use kas_app::services::MemoryService;
use kas_app::testing::{
    FakeHostProbe, FakeSettingsRepo, MemoryFakes, auto_governor, rejecting_memory_deps,
};
use kas_app::{AppEvent, BroadcastEventBus, EventBus, HostProbe, SettingsRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{
    BlobHash, FileIndex, Language, ProjectId, Repo, RepoId, RepoName, Symbol, SymbolKind,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[tokio::test]
async fn job_indexes_a_project_and_refreshes_on_save() {
    let world = job_world().await;
    spawn_refresh(&world, run_governor());

    wait_until_files(&world.memory, world.project, 1).await;
    seed_file(
        &world.fakes,
        "src/extra.rs",
        2,
        "beta",
        &[("src/lib.rs", 1), ("src/extra.rs", 2)],
    );
    let saved = world
        .deps
        .projects
        .get(world.project)
        .await
        .expect("load")
        .expect("project");
    world.bus.publish(AppEvent::ProjectSaved { project: saved });
    wait_until_files(&world.memory, world.project, 2).await;
}

#[tokio::test]
async fn paused_governor_skips_periodic_refresh() {
    let world = job_world().await;
    spawn_refresh(&world, paused_governor());

    tokio::time::sleep(Duration::from_millis(200)).await;
    let status = world.memory.status(world.project).await.expect("status");
    assert_eq!(status.files, 0);
}

struct JobWorld {
    bus: Arc<dyn EventBus>,
    deps: kas_app::Deps,
    fakes: MemoryFakes,
    memory: Arc<MemoryService>,
    project: ProjectId,
}

async fn job_world() -> JobWorld {
    let bus = BroadcastEventBus::shared(32);
    let deps = rejecting_memory_deps(Arc::clone(&bus));
    let fakes = MemoryFakes::new();
    let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
    let project = save_project_with_repo(&deps).await;
    seed_file(&fakes, "src/lib.rs", 1, "alpha", &[("src/lib.rs", 1)]);
    JobWorld {
        bus,
        deps,
        fakes,
        memory,
        project,
    }
}

fn spawn_refresh(world: &JobWorld, governor: Arc<kas_app::ResourceGovernor>) {
    spawn_memory_jobs_with(
        Arc::clone(&world.memory),
        world.deps.clone(),
        governor,
        Duration::from_millis(15),
        Duration::from_secs(30),
    );
}

fn run_governor() -> Arc<kas_app::ResourceGovernor> {
    auto_governor(
        Arc::new(FakeSettingsRepo::new()) as Arc<dyn SettingsRepo>,
        Arc::new(FakeHostProbe::new()) as Arc<dyn HostProbe>,
    )
}

fn paused_governor() -> Arc<kas_app::ResourceGovernor> {
    let probe = FakeHostProbe::new();
    let mut facts = FakeHostProbe::personal_8cpu_16gb();
    facts.on_battery = Some(true);
    probe.set_facts(facts);
    auto_governor(
        Arc::new(FakeSettingsRepo::new()) as Arc<dyn SettingsRepo>,
        Arc::new(probe) as Arc<dyn HostProbe>,
    )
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
    let (id, mut project) = save_named_project(deps, "MemoryJob", "memory-job-repo")
        .await
        .expect("save");
    let root = abs_path("memory-job-repo");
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
        repo: None,
        blob: hash,
        language: Language::Rust,
        symbols: vec![Symbol {
            name: name.to_owned(),
            qualified: name.to_owned(),
            kind: SymbolKind::Function,
            path: path.to_owned(),
            repo: None,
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
