use super::*;

#[tokio::test]
async fn list_messages_returns_unread_newest_first() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let project_id = agent.project_id.clone();
    let domain_project = project_id.as_str().parse().expect("project id");
    let domain_agent = parse_domain_agent_id(&agent.id);

    harness
        .mailbox
        .send(
            domain_project,
            Sender::User,
            Recipient::Agent { id: domain_agent },
            MessageKind::Note,
            "hello".into(),
            "please read".into(),
            None,
        )
        .await
        .expect("send message");

    send_request(
        &mut ws,
        RequestId(30),
        Command::ListMessages {
            project: project_id,
            limit: 50,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Messages { messages },
    } = expect_success(&mut ws, RequestId(30)).await
    else {
        panic!("expected Messages");
    };
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].subject, "hello");
    assert_eq!(messages[0].body, "please read");
    assert!(messages[0].read_at.is_none());
}
