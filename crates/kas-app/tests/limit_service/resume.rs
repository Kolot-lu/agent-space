use super::support::{continue_prompt, fixture, hit, seed_waiting, spawn_into_waiting};
use kas_app::{AppError, ProjectScope};
use kas_domain::{AgentCommand, AgentKind, AgentStatus, LimitKind};

#[tokio::test]
async fn resume_now_probes_agent() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "now", AgentKind::Worker, None).await;
    hit(&fx, &agent, LimitKind::Unknown, None).await;
    let out = fx
        .limits
        .resume_now(ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert!(matches!(
        out.status(),
        AgentStatus::Running | AgentStatus::Idle | AgentStatus::Failed { .. }
    ));
}

#[tokio::test]
async fn resume_after_limit_without_live_session() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "cold", AgentKind::Worker, None).await;
    let resumed = fx
        .agents
        .resume_after_limit(agent.id(), continue_prompt().to_owned())
        .await
        .unwrap();
    assert!(matches!(
        resumed.status(),
        AgentStatus::Running | AgentStatus::Idle
    ));
    let prompts = fx.connector.session(resumed.id()).unwrap().record().prompts;
    assert!(prompts.iter().any(|text| text == continue_prompt()));
}

#[tokio::test]
async fn resume_after_limit_with_live_session() {
    let fx = fixture().await;
    let live = spawn_into_waiting(&fx, "hot").await;
    let resumed = fx
        .agents
        .resume_after_limit(live.id(), continue_prompt().to_owned())
        .await
        .unwrap();
    assert_eq!(resumed.status(), &AgentStatus::Running);
    let prompts = fx.connector.session(live.id()).unwrap().record().prompts;
    assert_eq!(prompts.last().map(String::as_str), Some(continue_prompt()));
}

#[tokio::test]
async fn resume_after_limit_rejects_non_waiting() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "idle-ish", AgentKind::Worker, None).await;
    let mut agent = fx.deps.agents.get(agent.id()).await.unwrap().unwrap();
    agent.apply(AgentCommand::LimitReset).unwrap();
    fx.deps.agents.save(&agent).await.unwrap();
    let err = fx
        .agents
        .resume_after_limit(agent.id(), "x".into())
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Domain(_)));
}

#[tokio::test]
async fn resume_failure_marks_failed() {
    let fx = fixture().await;
    let live = spawn_into_waiting(&fx, "boom").await;
    fx.connector.session(live.id()).unwrap().fail_next_prompt();
    let err = fx
        .agents
        .resume_after_limit(live.id(), continue_prompt().to_owned())
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Provider(_) | AppError::Busy(_)));
    let failed = fx.deps.agents.get(live.id()).await.unwrap().unwrap();
    match failed.status() {
        AgentStatus::Failed { reason } => {
            assert!(
                reason.starts_with("limit reset, but the session could not be resumed:"),
                "{reason}"
            );
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}
