use super::*;

#[tokio::test]
async fn send_input_records_one_user_message_event() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;

    send_request(
        &mut ws,
        RequestId(22),
        Command::SendInput {
            agent: agent.id.clone(),
            text: "typed in agent chat".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(22)).await
    else {
        panic!("expected SendInput Done");
    };

    send_request(
        &mut ws,
        RequestId(23),
        Command::TailEvents {
            agent: agent.id,
            after_seq: 0,
            limit: 50,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::AgentEvents { events },
    } = expect_success(&mut ws, RequestId(23)).await
    else {
        panic!("expected AgentEvents");
    };
    let user_texts: Vec<_> = events
        .iter()
        .filter_map(|event| match &event.kind {
            kas_protocol::AgentEventKind::UserMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(user_texts, vec!["typed in agent chat"]);
}

#[tokio::test]
async fn tail_events_returns_history_and_pages_by_after_seq() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let domain_id = parse_domain_agent_id(&agent.id);
    let session = harness
        .connector
        .session(domain_id)
        .expect("live fake session");
    session.emit(AgentEventKind::Started).await;
    session
        .emit(AgentEventKind::AssistantText { text: "one".into() })
        .await;
    session
        .emit(AgentEventKind::AssistantText { text: "two".into() })
        .await;

    send_request(
        &mut ws,
        RequestId(20),
        Command::TailEvents {
            agent: agent.id.clone(),
            after_seq: 0,
            limit: 2,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::AgentEvents { events },
    } = expect_success(&mut ws, RequestId(20)).await
    else {
        panic!("expected AgentEvents");
    };
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].seq, 1);
    assert_eq!(events[1].seq, 2);
    assert!(events[0].seq < events[1].seq);

    send_request(
        &mut ws,
        RequestId(21),
        Command::TailEvents {
            agent: agent.id,
            after_seq: 2,
            limit: 10,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::AgentEvents { events },
    } = expect_success(&mut ws, RequestId(21)).await
    else {
        panic!("expected AgentEvents page");
    };
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].seq, 3);
}
