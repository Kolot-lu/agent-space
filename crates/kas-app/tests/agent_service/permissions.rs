use super::*;

async fn prompt_bash(fx: &Fixture, agent_id: AgentId) -> kas_domain::PermissionRequestId {
    fx.connector
        .session(agent_id)
        .unwrap()
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run ls".into(),
            options: allow_options(),
        })
        .await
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
