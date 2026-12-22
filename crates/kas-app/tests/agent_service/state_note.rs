//! State block delivery after a resume and after a live compaction.

use super::*;
use kas_app::TaskService;
use kas_app::services::{ContextService, MemoryService};
use kas_app::testing::{MemoryFakes, assign_and_start, create_titled_task};
use kas_domain::AgentEventKind;
use std::time::Duration;

const MARK: &str = "Continue from this state";

struct Setup {
    _git: tempfile::TempDir,
    service: AgentService,
    agent: Agent,
}

async fn setup(fx: &Fixture, signal: bool) -> Setup {
    let (git, project) = create_project(fx).await.unwrap();
    let (service, agent) = spawn_worker(fx, project.id(), PermissionMode::Manual).await;
    let memory = Arc::new(MemoryService::new(
        fx.deps.clone(),
        MemoryFakes::new().deps(),
    ));
    service.bind_context(Arc::new(ContextService::new(fx.deps.clone(), memory)));
    let tasks = TaskService::new(fx.deps.clone());
    let task = create_titled_task(&tasks, project.id(), "Resume me").await;
    assign_and_start(&tasks, task, agent.id()).await;
    fx.connector
        .set_compaction_signal(agent.model().provider.clone(), signal);
    Setup {
        _git: git,
        service,
        agent,
    }
}

fn blocks(fx: &Fixture) -> usize {
    fx.deliverer
        .recorded()
        .iter()
        .filter(|(_, body)| body.contains(MARK))
        .count()
}

async fn wait_for_blocks(fx: &Fixture, want: usize) {
    for _ in 0..100 {
        if blocks(fx) >= want {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn compact_during_turn(fx: &Fixture, setup: &Setup) {
    setup
        .service
        .send_input(ProjectScope::Owner, setup.agent.id(), "work".into())
        .await
        .unwrap();
    let session = fx.connector.session(setup.agent.id()).unwrap();
    session.emit(AgentEventKind::Compacted).await;
    session.emit_turn_finished().await;
}

#[tokio::test]
async fn resume_delivers_exactly_one_block() {
    let fx = fixture();
    let setup = setup(&fx, false).await;
    let id = setup.agent.id();
    setup.service.stop(ProjectScope::Owner, id).await.unwrap();
    assert_eq!(blocks(&fx), 0);
    setup.service.restart(id).await.unwrap();
    wait_for_blocks(&fx, 1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(blocks(&fx), 1);
    let body = &fx.deliverer.recorded()[0].1;
    assert!(body.contains("Resume me"), "{body}");
}

#[tokio::test]
async fn compaction_on_a_signalling_profile_delivers_one_block() {
    let fx = fixture();
    let setup = setup(&fx, true).await;
    compact_during_turn(&fx, &setup).await;
    wait_for_blocks(&fx, 1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(blocks(&fx), 1);
}

#[tokio::test]
async fn compaction_on_a_resume_only_profile_delivers_nothing() {
    let fx = fixture();
    let setup = setup(&fx, false).await;
    compact_during_turn(&fx, &setup).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(blocks(&fx), 0);
}

#[tokio::test]
async fn compaction_replayed_while_no_turn_runs_adds_no_block() {
    let fx = fixture();
    let setup = setup(&fx, true).await;
    let id = setup.agent.id();
    setup.service.stop(ProjectScope::Owner, id).await.unwrap();
    setup.service.restart(id).await.unwrap();
    wait_for_blocks(&fx, 1).await;
    let session = fx.connector.session(id).unwrap();
    session.emit(AgentEventKind::Compacted).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(blocks(&fx), 1);
}
