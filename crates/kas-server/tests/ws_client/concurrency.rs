use super::*;
use std::time::Duration;

#[tokio::test]
async fn slow_set_permission_mode_does_not_delay_list_agents() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let project_id = agent.project_id.clone();
    let domain_agent = parse_domain_agent_id(&agent.id);

    harness
        .connector
        .session(domain_agent)
        .expect("session")
        .delay_next_set_permission_mode(Duration::from_secs(2));

    send_request(
        &mut ws,
        RequestId(70),
        Command::SetPermissionMode {
            agent: agent.id.clone(),
            mode: PermissionMode::Auto,
        },
    )
    .await;
    // Give the slow handler a moment to start before listing.
    tokio::time::sleep(Duration::from_millis(50)).await;
    send_request(
        &mut ws,
        RequestId(71),
        Command::ListAgents {
            project: project_id,
        },
    )
    .await;

    let list_started = tokio::time::Instant::now();
    let mut saw_list = false;
    let mut saw_mode = false;
    while !(saw_list && saw_mode) {
        match tokio::time::timeout(Duration::from_secs(5), recv_server(&mut ws)).await {
            Ok(ServerMessage::Response {
                id: RequestId(71),
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Agents { .. },
                    },
            }) => {
                assert!(
                    list_started.elapsed() < Duration::from_millis(500),
                    "list_agents must not wait on the slow set_permission_mode"
                );
                saw_list = true;
            }
            Ok(ServerMessage::Response {
                id: RequestId(70),
                outcome: Outcome::Success { .. },
            }) => {
                saw_mode = true;
            }
            Ok(ServerMessage::Event { .. }) => {}
            Ok(other) => panic!("unexpected frame: {other:?}"),
            Err(elapsed) => panic!("timed out waiting for concurrent responses: {elapsed}"),
        }
    }
}
