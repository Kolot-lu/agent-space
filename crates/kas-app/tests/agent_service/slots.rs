use super::*;
use kas_app::ProjectScope;
use kas_app::ports::{PromptDelivery, QueuedKind};
use std::time::Duration;

struct Capped {
    fx: Fixture,
    clock: Arc<kas_app::testing::FixedClock>,
    service: AgentService,
    project: kas_domain::Project,
    _git: tempfile::TempDir,
}

/// Fixture whose sessions count toward a cap of `cap`, with a settable clock.
async fn capped(cap: u32) -> Capped {
    let (fx, clock) = clocked_fixture();
    fx.connector.assign_pids();
    let (git, project) = create_project(&fx).await.unwrap();
    let service = agents(&fx);
    service.set_live_cap(cap);
    Capped {
        fx,
        clock,
        service,
        project,
        _git: git,
    }
}

async fn spawn_named(c: &Capped, name: &str, kind: AgentKind) -> Agent {
    spawn_kind(&c.service, c.project.id(), name, kind).await
}

/// Cap 1 taken by an idle worker and a second worker queued behind it: `(first, queued)`.
async fn one_running_one_queued() -> (Capped, Agent, Agent) {
    let c = capped(1).await;
    let first = spawn_named(&c, "first", AgentKind::Worker).await;
    let queued = spawn_named(&c, "second", AgentKind::Worker).await;
    (c, first, queued)
}

fn queued_ids(c: &Capped) -> Vec<AgentId> {
    let (_, _, queued) = c.service.slots_snapshot();
    queued.into_iter().map(|entry| entry.agent).collect()
}

#[tokio::test]
async fn spawn_over_the_cap_evicts_the_longest_idle_worker() {
    let c = capped(2).await;
    let older = spawn_named(&c, "older", AgentKind::Worker).await;
    c.clock.advance(Duration::from_secs(30));
    let newer = spawn_named(&c, "newer", AgentKind::Worker).await;
    c.clock.advance(Duration::from_mins(1));
    let third = spawn_named(&c, "third", AgentKind::Worker).await;
    assert_eq!(third.status(), &AgentStatus::Idle);
    assert_eq!(
        agent_row(&c.service, older.id()).await.status(),
        &AgentStatus::Asleep
    );
    assert_eq!(
        agent_row(&c.service, newer.id()).await.status(),
        &AgentStatus::Idle
    );
    let (live, cap, queued) = c.service.slots_snapshot();
    assert_eq!((live, cap), (2, 2));
    assert_eq!(queued, Vec::new());
}

#[tokio::test]
async fn spawn_with_nothing_evictable_queues_and_starts_when_a_slot_frees() {
    let (c, first, queued) = one_running_one_queued().await;
    assert_eq!(queued.status(), &AgentStatus::Created);
    assert!(c.fx.connector.session(queued.id()).is_none());
    assert_eq!(queued_ids(&c), vec![queued.id()]);
    let (_, _, views) = c.service.slots_snapshot();
    assert_eq!(views[0].kind, QueuedKind::Spawn);

    for text in ["part one", "part two"] {
        let delivery = c
            .service
            .send_input(ProjectScope::Owner, queued.id(), text.into())
            .await
            .unwrap();
        assert_eq!(delivery, PromptDelivery::Queued { position: 1 });
    }

    c.service
        .stop(ProjectScope::Owner, first.id())
        .await
        .unwrap();
    assert_eq!(queued_ids(&c), Vec::<AgentId>::new());
    let row = agent_row(&c.service, queued.id()).await;
    assert_eq!(row.status(), &AgentStatus::Running);
    let prompts =
        c.fx.connector
            .session(queued.id())
            .unwrap()
            .record()
            .prompts;
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].contains("part one"));
    assert!(prompts[0].contains("part two"));
}

#[tokio::test]
async fn coordinators_bypass_the_cap() {
    let c = capped(1).await;
    spawn_named(&c, "worker", AgentKind::Worker).await;
    let coordinator = spawn_named(&c, "lead", AgentKind::Coordinator).await;
    assert_eq!(coordinator.status(), &AgentStatus::Idle);
    assert_eq!(queued_ids(&c), Vec::<AgentId>::new());
}

#[tokio::test]
async fn start_queued_now_starts_over_the_cap() {
    let (c, _first, queued) = one_running_one_queued().await;
    let started = c
        .service
        .start_queued_now(ProjectScope::Owner, queued.id())
        .await
        .unwrap();
    assert_eq!(started.status(), &AgentStatus::Idle);
    assert_eq!(queued_ids(&c), Vec::<AgentId>::new());
    let (live, _, _) = c.service.slots_snapshot();
    assert_eq!(live, 2);
}

#[tokio::test]
async fn stop_removes_a_queued_agent() {
    let (c, _first, queued) = one_running_one_queued().await;
    let stopped = c
        .service
        .stop(ProjectScope::Owner, queued.id())
        .await
        .unwrap();
    assert_eq!(stopped.status(), &AgentStatus::Stopped);
    assert_eq!(queued_ids(&c), Vec::<AgentId>::new());
}

#[tokio::test]
async fn wake_with_a_full_cap_queues_until_a_slot_frees() {
    let c = capped(1).await;
    let first = spawn_named(&c, "first", AgentKind::Worker).await;
    let sleeper = spawn_named(&c, "sleeper", AgentKind::Worker).await;
    c.service
        .start_queued_now(ProjectScope::Owner, sleeper.id())
        .await
        .unwrap();
    c.service
        .sleep(ProjectScope::Owner, sleeper.id())
        .await
        .unwrap();
    let woke = c
        .service
        .wake(ProjectScope::Owner, sleeper.id())
        .await
        .unwrap();
    assert_eq!(woke.status(), &AgentStatus::Asleep);
    assert_eq!(queued_ids(&c), vec![sleeper.id()]);
    c.service
        .stop(ProjectScope::Owner, first.id())
        .await
        .unwrap();
    assert_eq!(
        agent_row(&c.service, sleeper.id()).await.status(),
        &AgentStatus::Idle
    );
    assert_eq!(queued_ids(&c), Vec::<AgentId>::new());
}

#[tokio::test]
async fn recover_after_crash_requeues_queued_spawns() {
    let (c, _first, queued) = one_running_one_queued().await;
    let restarted = agents(&c.fx);
    restarted.set_live_cap(1);
    restarted.recover_after_crash().await.unwrap();
    let (_, _, views) = restarted.slots_snapshot();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].agent, queued.id());
}
