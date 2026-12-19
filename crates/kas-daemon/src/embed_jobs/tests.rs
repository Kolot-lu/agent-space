#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::spawn_embed_jobs_with;
use kas_app::ports::{Embedder, EmbedderStatus};
use kas_app::services::MemoryService;
use kas_app::testing::{MemoryFakes, RecordingEventBus, rejecting_memory_deps};
use kas_app::{AppEvent, EventBus};
use kas_domain::{MemoryKind, NewRecord, ProjectId, Sender};
use kas_embed::SwitchableEmbedder;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[tokio::test]
async fn off_embeds_nothing() {
    let (memory, project, _bus, switch, deps) = fixture(false).await;
    spawn_embed_jobs_with(Arc::clone(&memory), deps, switch, Duration::from_millis(20));
    tokio::time::sleep(Duration::from_millis(80)).await;
    let status = memory.status(project).await.expect("status");
    assert_eq!(status.vectors, (0, 1));
    assert_eq!(status.embedder, EmbedderStatus::Disabled);
}

#[tokio::test]
async fn on_embeds_until_coverage_and_publishes_progress() {
    let (memory, project, bus, switch, deps) = fixture(true).await;
    spawn_embed_jobs_with(Arc::clone(&memory), deps, switch, Duration::from_millis(20));
    wait_until_embedded(&memory, project, 1).await;
    let published = bus.published();
    assert!(
        published.iter().any(|event| matches!(
            event,
            AppEvent::MemoryIndexProgress {
                project: id,
                embedded: 1,
                total: 1,
            } if *id == project
        )),
        "expected MemoryIndexProgress, got {published:?}"
    );
}

async fn fixture(
    enabled: bool,
) -> (
    Arc<MemoryService>,
    ProjectId,
    Arc<RecordingEventBus>,
    Arc<SwitchableEmbedder>,
    kas_app::Deps,
) {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn EventBus>);
    let fakes = MemoryFakes::new();
    let switch = Arc::new(SwitchableEmbedder::new(
        Arc::clone(&fakes.embedder) as Arc<dyn Embedder>,
        enabled,
    ));
    let mut memory_deps = fakes.deps();
    memory_deps.embedder = Arc::clone(&switch) as Arc<dyn Embedder>;
    let memory = Arc::new(MemoryService::new(deps.clone(), memory_deps));
    let (project, _) = crate::memory_jobs::save_named_project(&deps, "EmbedJob", "embed-job-repo")
        .await
        .expect("save");
    memory
        .remember(
            project,
            Sender::User,
            NewRecord {
                kind: MemoryKind::Fact,
                title: "Needle".into(),
                body: "embed this chunk".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("remember");
    (memory, project, bus, switch, deps)
}

async fn wait_until_embedded(memory: &MemoryService, project: ProjectId, embedded: u64) {
    let started = Instant::now();
    loop {
        let status = memory.status(project).await.expect("status");
        if status.vectors.0 == embedded && status.vectors.1 == embedded {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "timed out waiting for embedded {embedded}, got {:?}",
            status.vectors
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
