use super::*;

async fn prompt_permission(
    fx: &Fixture,
    agent_id: AgentId,
    tool_title: &str,
    description: &str,
    mcp_server: Option<String>,
) -> kas_domain::PermissionRequestId {
    fx.connector
        .session(agent_id)
        .unwrap()
        .request_permission(PermissionPrompt {
            tool_title: tool_title.into(),
            description: description.into(),
            options: allow_options(),
            mcp_server,
        })
        .await
        .unwrap()
}

async fn prompt_bash(fx: &Fixture, agent_id: AgentId) -> kas_domain::PermissionRequestId {
    prompt_permission(fx, agent_id, "Bash", "run ls", None).await
}

#[tokio::test]
async fn permission_manual_stays_pending() {
    let fx = fixture();
    let (_git, service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "need tool").await;
    let request_id = prompt_bash(&fx, agent.id()).await;
    let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(request.status(), PermissionStatus::Pending));
    assert_eq!(
        service.get(agent.id()).await.unwrap().status(),
        &AgentStatus::WaitingPermission
    );
    assert_eq!(
        fx.connector
            .session(agent.id())
            .unwrap()
            .record()
            .answers
            .len(),
        0
    );
}

#[tokio::test]
async fn permission_auto_allows() {
    let fx = fixture();
    let (_git, service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Auto, "need tool").await;
    let request_id = prompt_bash(&fx, agent.id()).await;
    let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(
        request.status(),
        PermissionStatus::Answered {
            option_id,
            by: Answerer::Policy,
        } if option_id == "allow"
    ));
    assert_eq!(
        service.get(agent.id()).await.unwrap().status(),
        &AgentStatus::Running
    );
    let answers = fx.connector.session(agent.id()).unwrap().record().answers;
    assert_eq!(answers, vec![(request_id, "allow".into())]);
}

#[tokio::test]
async fn own_mcp_tool_is_allowed_by_policy_in_manual() {
    let fx = fixture();
    let (_git, service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "need tool").await;
    let request_id = prompt_permission(
        &fx,
        agent.id(),
        "kas: list_agents",
        "list agents",
        Some(kas_app::OWN_MCP_SERVER.into()),
    )
    .await;
    let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(
        request.status(),
        PermissionStatus::Answered {
            by: Answerer::Policy,
            ..
        }
    ));
    let pending = service
        .list_pending_permissions(agent.project_id())
        .await
        .unwrap();
    assert!(
        pending.is_empty(),
        "own MCP prompts must not stay in Needs you"
    );
    let answers = fx.connector.session(agent.id()).unwrap().record().answers;
    assert_eq!(answers, vec![(request_id, "allow".into())]);
    assert_eq!(
        service.get(agent.id()).await.unwrap().status(),
        &AgentStatus::Running,
        "own MCP auto-allow must not leave the agent WaitingPermission"
    );
}

#[tokio::test]
async fn non_kas_mcp_stays_pending_in_manual() {
    let fx = fixture();
    let (_git, _service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "need tool").await;
    let request_id = prompt_permission(
        &fx,
        agent.id(),
        "other: tool",
        "external",
        Some("other".into()),
    )
    .await;
    let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(request.status(), PermissionStatus::Pending));
}
