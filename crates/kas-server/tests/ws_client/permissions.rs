use super::*;

#[tokio::test]
async fn list_pending_permissions_then_gone_after_answer() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let project_id = agent.project_id.clone();
    let domain_agent = parse_domain_agent_id(&agent.id);
    send_request(
        &mut ws,
        RequestId(39),
        Command::SendInput {
            agent: agent.id.clone(),
            text: "need tool".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(39)).await
    else {
        panic!("expected SendInput Done");
    };
    let request_id = harness
        .connector
        .session(domain_agent)
        .expect("session")
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run ls".into(),
            options: allow_options(),
            mcp_server: None,
        })
        .await
        .expect("permission recorded");

    send_request(
        &mut ws,
        RequestId(40),
        Command::ListPendingPermissions {
            project: project_id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Permissions { requests },
    } = expect_success(&mut ws, RequestId(40)).await
    else {
        panic!("expected Permissions");
    };
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].id.as_str(), request_id.to_string());
    assert!(matches!(requests[0].status, PermissionStatus::Pending));

    send_request(
        &mut ws,
        RequestId(41),
        Command::AnswerPermission {
            request: requests[0].id.clone(),
            option_id: "allow".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(41)).await
    else {
        panic!("expected Done");
    };

    send_request(
        &mut ws,
        RequestId(42),
        Command::ListPendingPermissions {
            project: project_id,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Permissions { requests },
    } = expect_success(&mut ws, RequestId(42)).await
    else {
        panic!("expected empty Permissions");
    };
    assert_eq!(requests.len(), 0);
}
