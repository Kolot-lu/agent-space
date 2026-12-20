use super::*;

fn agent_saved_modes(bus: &RecordingEventBus) -> Vec<PermissionMode> {
    bus.published()
        .into_iter()
        .filter_map(|event| match event {
            AppEvent::AgentSaved { agent } => Some(agent.permission_mode()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn set_permission_mode_live_updates_session_and_publishes() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let before = agent_saved_modes(&fx.bus).len();
    let updated = service
        .set_permission_mode(
            kas_app::ProjectScope::Owner,
            agent.id(),
            PermissionMode::Auto,
        )
        .await
        .unwrap();
    assert_eq!(updated.permission_mode(), PermissionMode::Auto);
    assert_eq!(
        fx.connector
            .session(agent.id())
            .unwrap()
            .record()
            .permission_modes,
        vec![PermissionMode::Auto]
    );
    let modes = agent_saved_modes(&fx.bus);
    assert!(modes.len() > before);
    assert_eq!(modes.last().copied(), Some(PermissionMode::Auto));
}

#[tokio::test]
async fn set_permission_mode_non_live_stores_without_session_call() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let seeded = seed_agent(
        &fx,
        project.id(),
        "offline",
        AgentStatus::Stopped,
        Some("sess-offline"),
    )
    .await;
    let service = agents(&fx);
    let updated = service
        .set_permission_mode(
            kas_app::ProjectScope::Owner,
            seeded.id(),
            PermissionMode::AcceptEdits,
        )
        .await
        .unwrap();
    assert_eq!(updated.permission_mode(), PermissionMode::AcceptEdits);
    assert!(fx.connector.session(seeded.id()).is_none());
}

#[tokio::test]
async fn set_permission_mode_session_error_still_stores_mode() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    fx.connector
        .session(agent.id())
        .unwrap()
        .fail_next_set_permission_mode();
    let updated = service
        .set_permission_mode(
            kas_app::ProjectScope::Owner,
            agent.id(),
            PermissionMode::Auto,
        )
        .await
        .expect("stored mode wins over live session failure");
    assert_eq!(updated.permission_mode(), PermissionMode::Auto);
    assert_eq!(
        service
            .get(kas_app::ProjectScope::Owner, agent.id())
            .await
            .unwrap()
            .permission_mode(),
        PermissionMode::Auto
    );
}

async fn seed_pending(fx: &Fixture, agent_id: AgentId, title: &str) -> PermissionRequestId {
    let id = PermissionRequestId::from_uuid(fx.deps.ids.next_uuid());
    let request = PermissionRequest::new(
        id,
        agent_id,
        title.into(),
        "run ls".into(),
        allow_options(),
        fx.deps.clock.now(),
    )
    .unwrap();
    fx.deps.permissions.save(&request).await.unwrap();
    id
}

#[tokio::test]
async fn set_permission_mode_auto_answers_pending_by_policy() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let first = seed_pending(&fx, agent.id(), "Bash").await;
    let second = seed_pending(&fx, agent.id(), "Bash").await;
    service
        .set_permission_mode(
            kas_app::ProjectScope::Owner,
            agent.id(),
            PermissionMode::Auto,
        )
        .await
        .unwrap();
    for request_id in [first, second] {
        assert_policy_allow(&fx, request_id).await;
    }
    let answers = fx.connector.session(agent.id()).unwrap().record().answers;
    assert_eq!(
        answers,
        vec![(first, "allow".into()), (second, "allow".into())]
    );
}

#[tokio::test]
async fn set_permission_mode_unknown_id_is_not_found() {
    let fx = fixture();
    let service = agents(&fx);
    let missing = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let err = service
        .set_permission_mode(kas_app::ProjectScope::Owner, missing, PermissionMode::Auto)
        .await
        .expect_err("missing agent");
    assert!(matches!(
        err,
        kas_app::AppError::NotFound {
            entity: "agent",
            ..
        }
    ));
}
