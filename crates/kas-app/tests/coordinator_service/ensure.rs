use super::*;

/// The card's requirement: the coordinator role is not hardcoded to one provider id.
#[tokio::test]
async fn ensure_started_spawns_with_two_different_providers_as_coordinator() {
    let fx = fixture("fake-default").await;
    fx.connector
        .allow_model("fake-one", "default", &[], true)
        .expect("fake-one");
    fx.connector
        .allow_model("fake-two", "default", &[], true)
        .expect("fake-two");
    let (_git_a, project_a) = make_project(&fx, "project-a").await;
    let (_git_b, project_b) = make_project(&fx, "project-b").await;
    fx.settings
        .set_project_defaults(
            project_a.id(),
            Some(ModelDefaults {
                coordinator: model("fake-one"),
                worker: model("fake-one"),
            }),
        )
        .await
        .expect("project a defaults");
    fx.settings
        .set_project_defaults(
            project_b.id(),
            Some(ModelDefaults {
                coordinator: model("fake-two"),
                worker: model("fake-two"),
            }),
        )
        .await
        .expect("project b defaults");

    let agent_a = fx
        .coordinator
        .ensure_started(project_a.id(), PermissionMode::Manual)
        .await
        .expect("project a coordinator");
    let agent_b = fx
        .coordinator
        .ensure_started(project_b.id(), PermissionMode::Manual)
        .await
        .expect("project b coordinator");

    assert_eq!(agent_a.kind(), AgentKind::Coordinator);
    assert_eq!(agent_b.kind(), AgentKind::Coordinator);
    assert_eq!(agent_a.model().provider.as_str(), "fake-one");
    assert_eq!(agent_b.model().provider.as_str(), "fake-two");
}

/// The coordinator must not auto-approve its own tool calls: nobody is guaranteed to be
/// present to answer them, but the UI's "needs you" inbox is where they belong, not a bypass.
#[tokio::test]
async fn spawn_uses_manual_permission_mode() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "manual-permissions").await;

    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");

    assert_eq!(
        agent.permission_mode(),
        PermissionMode::Manual,
        "coordinator must spawn with manual permission mode"
    );
}

/// A coordinator whose provider process died must come back on the next message instead of
/// blocking the project's chat with "failed with no session to resume".
#[tokio::test]
async fn ensure_started_resumes_failed_coordinator_with_session() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "failed-coordinator").await;
    let first = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("first ensure_started");
    let mut failed = coordinator_on(&fx, project.id()).await;
    assert!(failed.session_id().is_some(), "spawn records a session");
    failed
        .apply(kas_domain::AgentCommand::Fail {
            reason: "Incoming transport closed".into(),
        })
        .expect("fail");
    fx.deps.agents.save(&failed).await.expect("save failed");

    let resumed = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("failed coordinator must resume");

    assert_eq!(resumed.id(), first.id(), "same coordinator row is reused");
    assert!(
        !resumed.status().is_terminal(),
        "resumed coordinator is live, got {}",
        resumed.status().name()
    );
}

#[tokio::test]
async fn ensure_started_rejects_provider_without_mcp() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "no-mcp").await;
    // Settings validation requires MCP for coordinator defaults; deny MCP after persist so
    // [`CoordinatorService`] still rejects at spawn time.
    fx.connector
        .allow_model("fake-no-mcp", "default", &[], true)
        .expect("catalog");
    fx.settings
        .set_project_defaults(
            project.id(),
            Some(ModelDefaults {
                coordinator: model("fake-no-mcp"),
                worker: model("fake-no-mcp"),
            }),
        )
        .await
        .expect("project defaults");
    fx.connector.deny_mcp(provider("fake-no-mcp"));

    let err = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect_err("provider without mcp support must be rejected");
    assert!(matches!(err, AppError::Validation(_)), "got: {err:?}");
}

#[tokio::test]
async fn ensure_started_concurrent_calls_create_one_agent() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "concurrent").await;

    let mut handles = Vec::new();
    for _ in 0..8 {
        let coordinator = Arc::clone(&fx.coordinator);
        let project_id = project.id();
        handles.push(tokio::spawn(async move {
            coordinator
                .ensure_started(project_id, PermissionMode::Manual)
                .await
        }));
    }
    for handle in handles {
        handle.await.expect("join").expect("ensure_started");
    }

    let agents = fx
        .deps
        .agents
        .list_by_project(project.id())
        .await
        .expect("list agents");
    let coordinators = agents
        .into_iter()
        .filter(|agent| agent.kind() == AgentKind::Coordinator)
        .count();
    assert_eq!(coordinators, 1, "exactly one coordinator must be created");
}
