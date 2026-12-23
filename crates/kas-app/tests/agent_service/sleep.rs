use super::*;
use kas_app::ProjectScope;
use kas_app::ports::PromptDelivery;
use kas_domain::{AgentEventKind, SleepReason};

const FRESH_LINE: &str = "Your previous session was closed";

async fn kinds(fx: &Fixture, id: AgentId) -> Vec<AgentEventKind> {
    let events = fx.deps.event_log.tail(id, 0, 200).await.unwrap();
    events.into_iter().map(|event| event.kind).collect()
}

fn provider() -> kas_domain::ProviderId {
    kas_app::testing::sample_model().provider
}

/// A worker put to sleep; `resume` says whether its provider reloads sessions.
async fn asleep_worker(fx: &Fixture, resume: bool) -> (tempfile::TempDir, AgentService, Agent) {
    fx.connector.set_resume(provider(), resume);
    let (git, service, agent) = spawn_manual_worker(fx).await;
    let slept = service
        .sleep(ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(slept.status(), &AgentStatus::Asleep);
    (git, service, slept)
}

async fn prompt(service: &AgentService, id: AgentId, text: &str) -> AppResult<PromptDelivery> {
    service
        .send_input(ProjectScope::Owner, id, text.into())
        .await
}

fn last_prompt(fx: &Fixture, id: AgentId) -> String {
    let record = fx.connector.session(id).unwrap().record();
    record.prompts.last().cloned().unwrap()
}

#[tokio::test]
async fn sleep_closes_the_session_once_and_keeps_history() {
    let fx = fixture();
    let (_git, service, agent) = asleep_worker(&fx, false).await;
    let launched = fx.connector.launches().pop().unwrap();
    assert!(agent.session_id().is_some());
    assert_eq!(launched.agent_id, agent.id());
    assert!(fx.connector.session(agent.id()).unwrap().record().closed);
    assert!(fx.mcp.revoked().contains(&agent.id()));
    let closed = kinds(&fx, agent.id())
        .await
        .into_iter()
        .filter(|kind| {
            matches!(
                kind,
                AgentEventKind::SessionClosed {
                    reason: SleepReason::Manual
                }
            )
        })
        .count();
    assert_eq!(closed, 1);
    let again = service.sleep(ProjectScope::Owner, agent.id()).await;
    assert!(matches!(again, Err(kas_app::AppError::Domain(_))));
}

#[tokio::test]
async fn sleep_leaves_a_running_agent_alone() {
    let fx = fixture();
    let (_git, service, agent) = spawn_worker_prompted(&fx, PermissionMode::Manual, "busy").await;
    let closed = service
        .sleep_if_idle(agent.id(), SleepReason::IdleTimeout { minutes: 15 })
        .await
        .unwrap();
    assert!(!closed);
    assert_eq!(
        agent_row(&service, agent.id()).await.status(),
        &AgentStatus::Running
    );
    assert!(!fx.connector.session(agent.id()).unwrap().record().closed);
}

#[tokio::test]
async fn sleep_closes_a_limit_wait_but_keeps_its_status() {
    let fx = fixture();
    let (_git, service, agent) = spawn_worker_prompted(&fx, PermissionMode::Manual, "busy").await;
    let fake = fx.connector.session(agent.id()).unwrap();
    fake.emit(AgentEventKind::LimitHit {
        kind: kas_domain::LimitKind::Window5h,
        resets_at: None,
        message: "limit".into(),
    })
    .await;
    let closed = service
        .sleep_if_idle(agent.id(), SleepReason::LowMemory { used_percent: 90 })
        .await
        .unwrap();
    assert!(closed);
    assert!(fake.record().closed);
    assert!(!service.has_live_session(agent.id()));
    let row = agent_row(&service, agent.id()).await;
    assert!(matches!(row.status(), AgentStatus::WaitingLimit { .. }));
}

#[tokio::test]
async fn prompt_wakes_an_asleep_agent_by_reloading_its_session() {
    let fx = fixture();
    let (_git, service, agent) = asleep_worker(&fx, true).await;
    let delivery = prompt(&service, agent.id(), "next step").await.unwrap();
    assert_eq!(delivery, PromptDelivery::Sent);
    let launch = fx.connector.launches().pop().unwrap();
    assert_eq!(launch.resume_session.as_ref(), agent.session_id());
    let row = agent_row(&service, agent.id()).await;
    assert_eq!(row.status(), &AgentStatus::Running);
    assert_eq!(row.session_id(), agent.session_id());
    let prompt = last_prompt(&fx, agent.id());
    assert!(prompt.contains("next step"));
    assert!(!prompt.contains(FRESH_LINE));
    assert!(
        kinds(&fx, agent.id())
            .await
            .contains(&AgentEventKind::SessionResumed { fresh: false })
    );
}

#[tokio::test]
async fn prompt_without_reload_support_starts_fresh_with_the_state_block() {
    let fx = fixture();
    let (_git, service, agent) = asleep_worker(&fx, false).await;
    prompt(&service, agent.id(), "carry on").await.unwrap();
    let launch = fx.connector.launches().pop().unwrap();
    assert!(launch.resume_session.is_none());
    let row = agent_row(&service, agent.id()).await;
    assert_ne!(row.session_id(), agent.session_id());
    let prompt = last_prompt(&fx, agent.id());
    assert!(prompt.contains(FRESH_LINE));
    assert!(prompt.contains("carry on"));
    assert!(
        kinds(&fx, agent.id())
            .await
            .contains(&AgentEventKind::SessionResumed { fresh: true })
    );
}

#[tokio::test]
async fn failed_reload_falls_back_to_a_fresh_session() {
    let fx = fixture();
    let (_git, service, agent) = asleep_worker(&fx, true).await;
    let before = fx.connector.launches().len();
    fx.connector.fail_next_resume();
    prompt(&service, agent.id(), "retry").await.unwrap();
    let launches = fx.connector.launches();
    assert_eq!(launches.len(), before + 2);
    assert!(launches[before].resume_session.is_some());
    assert!(launches[before + 1].resume_session.is_none());
    assert!(last_prompt(&fx, agent.id()).contains(FRESH_LINE));
    assert_eq!(
        agent_row(&service, agent.id()).await.status(),
        &AgentStatus::Running
    );
}

#[tokio::test]
async fn reload_and_fresh_start_both_failing_stops_the_agent() {
    let fx = fixture();
    let (_git, service, agent) = asleep_worker(&fx, true).await;
    fx.connector.fail_next_starts(2);
    let result = prompt(&service, agent.id(), "wake").await;
    assert!(result.is_err());
    let row = agent_row(&service, agent.id()).await;
    assert_eq!(row.status(), &AgentStatus::Stopped);
    assert_eq!(row.session_id(), agent.session_id());
    assert!(!service.has_live_session(agent.id()));
}

#[tokio::test]
async fn sleep_racing_a_prompt_never_prompts_a_closed_session() {
    let fx = fixture();
    let (_git, service, agent) = spawn_manual_worker(&fx).await;
    let (slept, sent) = tokio::join!(
        service.sleep_if_idle(agent.id(), SleepReason::IdleTimeout { minutes: 1 }),
        service.send_input(ProjectScope::Owner, agent.id(), "race".into()),
    );
    slept.unwrap();
    assert_eq!(sent.unwrap(), PromptDelivery::Sent);
    assert_eq!(
        agent_row(&service, agent.id()).await.status(),
        &AgentStatus::Running
    );
    let session = fx.connector.session(agent.id()).unwrap().record();
    assert!(!session.closed);
    assert!(session.prompts.iter().any(|prompt| prompt.contains("race")));
}

#[tokio::test]
async fn explicit_wake_starts_the_session_without_a_prompt() {
    let fx = fixture();
    let (_git, service, agent) = asleep_worker(&fx, true).await;
    let woke = service.wake(ProjectScope::Owner, agent.id()).await.unwrap();
    assert_eq!(woke.status(), &AgentStatus::Idle);
    assert!(service.has_live_session(agent.id()));
    let prompts = fx.connector.session(agent.id()).unwrap().record().prompts;
    assert_eq!(prompts, Vec::<String>::new());
}
