use super::*;
use kas_app::ProjectScope;

struct MessageFixture {
    ws: kas_server::testing::WsStream,
    harness: UiHarness,
    _git: tempfile::TempDir,
    project_id: kas_protocol::ProjectId,
    domain_project: kas_domain::ProjectId,
    domain_agent: DomainAgentId,
    agent_id: kas_protocol::AgentId,
}

/// Builds a welcomed UI client with one idle worker and parsed domain ids.
async fn spawn_idle_worker() -> MessageFixture {
    let git = make_git_dir();
    let (mut ws, harness) = connect_welcomed("secret").await;
    let agent = create_spawn_and_list_idle(
        &mut ws,
        git.path().to_string_lossy().into_owned(),
        sample_new_agent(),
    )
    .await;
    MessageFixture {
        domain_project: agent.project_id.as_str().parse().expect("project id"),
        domain_agent: parse_domain_agent_id(&agent.id),
        agent_id: agent.id.clone(),
        project_id: agent.project_id.clone(),
        ws,
        harness,
        _git: git,
    }
}

async fn post_note(fx: &MessageFixture, subject: &str, body: &str) {
    fx.harness
        .mailbox
        .send(
            ProjectScope::Owner,
            fx.domain_project,
            Sender::User,
            Recipient::Agent {
                id: fx.domain_agent,
            },
            MessageKind::Note,
            subject.into(),
            body.into(),
            None,
        )
        .await
        .expect("send message");
}

async fn list_project_messages(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
    request_id: RequestId,
) -> Vec<kas_protocol::Message> {
    send_request(ws, request_id, Command::ListMessages { project, limit: 50 }).await;
    let Outcome::Success {
        output: CommandOutput::Messages { messages },
    } = expect_success(ws, request_id).await
    else {
        panic!("expected Messages");
    };
    messages
}

/// Unread listing stays unread when the recipient cannot auto-deliver (Stopped).
#[tokio::test]
async fn list_messages_returns_unread_newest_first() {
    let mut fx = spawn_idle_worker().await;

    send_request(
        &mut fx.ws,
        RequestId(29),
        Command::StopAgent {
            agent: fx.agent_id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Agent { agent: stopped },
    } = expect_success(&mut fx.ws, RequestId(29)).await
    else {
        panic!("expected Agent after StopAgent");
    };
    assert_eq!(stopped.status, AgentStatus::Stopped);

    post_note(&fx, "older", "first note").await;
    post_note(&fx, "newer", "second note").await;

    let messages = list_project_messages(&mut fx.ws, fx.project_id.clone(), RequestId(32)).await;
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].subject, "newer");
    assert_eq!(messages[0].body, "second note");
    assert!(messages[0].read_at.is_none());
    assert_eq!(messages[1].subject, "older");
    assert_eq!(messages[1].body, "first note");
    assert!(messages[1].read_at.is_none());
}

/// Idle auto-delivery marks the note read so `ListMessages` shows `read_at`.
#[tokio::test]
async fn idle_auto_delivery_marks_message_read() {
    let mut fx = spawn_idle_worker().await;
    post_note(&fx, "hello", "please read").await;

    let messages = list_project_messages(&mut fx.ws, fx.project_id.clone(), RequestId(30)).await;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].subject, "hello");
    assert_eq!(messages[0].body, "please read");
    assert!(messages[0].read_at.is_some());
}

#[tokio::test]
async fn removed_agent_is_listed_only_when_asked_for() {
    let mut fx = spawn_idle_worker().await;
    let agent = fx.agent_id.clone();
    send_request(
        &mut fx.ws,
        RequestId(40),
        Command::StopAgent {
            agent: agent.clone(),
        },
    )
    .await;
    expect_success(&mut fx.ws, RequestId(40)).await;
    send_request(
        &mut fx.ws,
        RequestId(41),
        Command::RemoveAgent {
            agent: agent.clone(),
            confirm: false,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::AgentRemoval { removal },
    } = expect_success(&mut fx.ws, RequestId(41)).await
    else {
        panic!("expected AgentRemoval");
    };
    assert!(removal.removed);

    for (request, include_removed) in [(RequestId(42), false), (RequestId(43), true)] {
        send_request(
            &mut fx.ws,
            request,
            Command::ListAgents {
                project: fx.project_id.clone(),
                include_removed,
            },
        )
        .await;
        let Outcome::Success {
            output: CommandOutput::Agents { agents },
        } = expect_success(&mut fx.ws, request).await
        else {
            panic!("expected Agents");
        };
        let listed = agents.iter().find(|row| row.id == agent);
        assert_eq!(listed.is_some(), include_removed);
        assert_eq!(
            listed.is_some_and(|row| row.removed_at.is_some()),
            include_removed
        );
    }
}
