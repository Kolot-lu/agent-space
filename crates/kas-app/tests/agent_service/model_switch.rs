use super::*;
use kas_domain::{AgentEventKind, ModelChoice, ModelId, ReasoningEffort};

fn choice(model: &str, effort: Option<&str>) -> ModelChoice {
    ModelChoice {
        provider: sample_model().provider,
        model: ModelId::new(model).unwrap(),
        reasoning_effort: effort.map(|value| ReasoningEffort::new(value).unwrap()),
    }
}

#[tokio::test]
async fn set_model_live_switches_session_and_saves() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let next = choice("sonnet", Some("high"));
    let updated = service
        .set_model(ProjectScope::Owner, agent.id(), next.clone())
        .await
        .unwrap();
    assert_eq!(updated.model(), &next);
    assert_eq!(
        fx.connector.session(agent.id()).unwrap().record().models,
        vec![next.clone()]
    );
    let stored = service.get(ProjectScope::Owner, agent.id()).await.unwrap();
    assert_eq!(stored.model(), &next);
}

#[tokio::test]
async fn set_model_for_a_stopped_agent_only_saves() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service.stop(ProjectScope::Owner, agent.id()).await.unwrap();
    let before = fx
        .connector
        .session(agent.id())
        .unwrap()
        .record()
        .models
        .len();
    let next = choice("sonnet", None);
    let updated = service
        .set_model(ProjectScope::Owner, agent.id(), next.clone())
        .await
        .unwrap();
    assert_eq!(updated.model(), &next);
    let after = fx
        .connector
        .session(agent.id())
        .unwrap()
        .record()
        .models
        .len();
    assert_eq!(
        before, after,
        "a stopped agent has no live session to switch"
    );
}

#[tokio::test]
async fn set_model_the_provider_cannot_switch_live_keeps_the_stored_choice() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    fx.connector
        .session(agent.id())
        .unwrap()
        .fail_next_set_model();
    let err = service
        .set_model(ProjectScope::Owner, agent.id(), choice("sonnet", None))
        .await
        .unwrap_err();
    assert!(matches!(err, kas_app::AppError::Validation(_)), "{err:?}");
    let stored = service.get(ProjectScope::Owner, agent.id()).await.unwrap();
    assert_eq!(stored.model(), &sample_model());
}

#[tokio::test]
async fn set_model_rejects_another_provider() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let mut other = choice("sonnet", None);
    other.provider = kas_domain::ProviderId::new("cursor").unwrap();
    let err = service
        .set_model(ProjectScope::Owner, agent.id(), other)
        .await
        .unwrap_err();
    assert!(matches!(err, kas_app::AppError::Validation(_)), "{err:?}");
}

#[tokio::test]
async fn context_usage_event_is_stored_on_the_agent_not_billed() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    fx.connector
        .session(agent.id())
        .unwrap()
        .emit(AgentEventKind::ContextUsage {
            used_tokens: 144_000,
            window_tokens: 400_000,
        })
        .await;
    let stored = service.get(ProjectScope::Owner, agent.id()).await.unwrap();
    let context = stored.context_usage().expect("context usage stored");
    assert_eq!(
        (context.used_tokens, context.window_tokens),
        (144_000, 400_000)
    );
    assert_eq!(stored.token_usage().total(), 0);
}
