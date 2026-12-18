use super::*;
use kas_domain::LimitKind;
use time::OffsetDateTime;

#[tokio::test]
async fn limit_hit_while_running_waits_and_ignores_turn_finished() {
    let fx = fixture();
    let (_git, service, agent) = spawn_worker_prompted(&fx, PermissionMode::Manual, "busy").await;
    assert_eq!(
        service.get(agent.id()).await.unwrap().status(),
        &AgentStatus::Running
    );
    let resets_at = Some(OffsetDateTime::UNIX_EPOCH);
    let fake = fx.connector.session(agent.id()).unwrap();
    fake.emit(kas_domain::AgentEventKind::LimitHit {
        kind: LimitKind::Window5h,
        resets_at,
        message: "5-hour limit reached".into(),
    })
    .await;
    let limited = service.get(agent.id()).await.unwrap();
    match limited.status() {
        AgentStatus::WaitingLimit {
            provider,
            resets_at: got,
        } => {
            assert_eq!(provider, &limited.model().provider);
            assert_eq!(*got, resets_at);
        }
        other => panic!("expected WaitingLimit, got {other:?}"),
    }
    fake.emit_turn_finished().await;
    let still = service.get(agent.id()).await.unwrap();
    assert!(matches!(still.status(), AgentStatus::WaitingLimit { .. }));
}

#[tokio::test]
async fn limit_hit_while_idle_is_dropped() {
    let fx = fixture();
    let (_git, service, agent) = spawn_manual_worker(&fx).await;
    assert_eq!(
        service.get(agent.id()).await.unwrap().status(),
        &AgentStatus::Idle
    );
    let fake = fx.connector.session(agent.id()).unwrap();
    fake.emit(kas_domain::AgentEventKind::LimitHit {
        kind: LimitKind::Unknown,
        resets_at: None,
        message: "usage limit".into(),
    })
    .await;
    let after = service.get(agent.id()).await.unwrap();
    assert_eq!(after.status(), &AgentStatus::Idle);
}

async fn spawn_manual_worker(
    fx: &Fixture,
) -> (tempfile::TempDir, kas_app::AgentService, kas_domain::Agent) {
    let (git, project) = create_project(fx).await.unwrap();
    let (service, agent) = spawn_worker(fx, project.id(), PermissionMode::Manual).await;
    (git, service, agent)
}
