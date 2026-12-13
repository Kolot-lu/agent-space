use super::*;

#[tokio::test]
async fn hello_create_project_spawn_agent_reaches_idle() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    assert_eq!(agent.name, "worker");
    assert_eq!(agent.status, AgentStatus::Idle);
}

#[tokio::test]
async fn set_permission_mode_returns_agent_and_pushes_saved() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    assert_eq!(agent.permission_mode, PermissionMode::Manual);
    let agent_id = agent.id.clone();
    send_request(
        &mut ws,
        RequestId(10),
        Command::SetPermissionMode {
            agent: agent_id.clone(),
            mode: PermissionMode::Auto,
        },
    )
    .await;
    let mut saw_saved = false;
    let mut updated = None;
    for _ in 0..20 {
        match recv_server(&mut ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Agent { agent: returned },
                    },
            } => {
                assert_eq!(id, RequestId(10));
                updated = Some(returned);
            }
            ServerMessage::Event {
                event: kas_protocol::Event::AgentSaved { agent: saved },
            } if saved.id == agent_id && saved.permission_mode == PermissionMode::Auto => {
                saw_saved = true;
            }
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame: {other:?}"),
        }
        if updated.is_some() && saw_saved {
            break;
        }
    }
    let updated = updated.expect("SetPermissionMode response");
    assert_eq!(updated.permission_mode, PermissionMode::Auto);
    assert!(saw_saved, "expected AgentSaved event with Auto mode");
}
