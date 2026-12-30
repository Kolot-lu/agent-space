use super::*;
use std::time::Duration;

#[tokio::test]
async fn send_input_records_one_user_message_event() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;

    send_input_sent(&mut ws, 22, &agent.id, "typed in agent chat", Vec::new()).await;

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
            kas_protocol::AgentEventKind::UserMessage { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(user_texts, vec!["typed in agent chat"]);
}

#[tokio::test]
async fn tail_events_returns_history_and_pages_by_after_seq() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("secret").await;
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
    // Words that follow each other closely are joined, and the last waits out its window.
    tokio::time::sleep(Duration::from_millis(250)).await;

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

#[tokio::test]
async fn a_connection_that_fell_behind_is_told_to_read_again() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    // The bus holds 64 events and this runtime cannot run the server while the burst is
    // published, so the connection loses most of it.
    for _ in 0..300 {
        harness
            .deps
            .bus
            .publish(kas_app::AppEvent::SessionSlotsChanged);
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut missed = None;
    while missed.is_none() && tokio::time::Instant::now() < deadline {
        if let Some(ServerMessage::Event {
            event: Event::Resync { missed: count },
        }) = recv_server_timeout(&mut ws, Duration::from_millis(200)).await
        {
            missed = Some(count);
        }
    }
    assert!(missed.is_some_and(|count| count > 0), "{missed:?}");
}
