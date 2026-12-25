//! `/ui` prompt queue: a message sent during a turn is queued, listed, edited and removed.

use super::*;
use kas_protocol::{PromptDelivery, QueuedPromptId};
use kas_server::testing::request_outcome as request;

async fn queued(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    agent: &kas_protocol::AgentId,
) -> Vec<kas_protocol::QueuedPromptDto> {
    let Outcome::Success {
        output: CommandOutput::QueuedPrompts { prompts },
    } = request(
        ws,
        id,
        Command::ListQueuedPrompts {
            agent: agent.clone(),
        },
    )
    .await
    else {
        panic!("expected QueuedPrompts");
    };
    prompts
}

#[tokio::test]
async fn input_during_a_turn_is_queued_and_editable() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secret").await;
    send_input_sent(&mut ws, 20, &agent.id, "start the work", Vec::new()).await;

    let outcome = request(
        &mut ws,
        21,
        Command::SendInput {
            agent: agent.id.clone(),
            text: "and add tests".into(),
            attachments: Vec::new(),
        },
    )
    .await;
    let Outcome::Success {
        output:
            CommandOutput::PromptDelivery {
                delivery: PromptDelivery::QueuedForTurn { prompt, position },
            },
    } = outcome
    else {
        panic!("expected QueuedForTurn, got {outcome:?}");
    };
    assert_eq!(position, 1);
    let listed = queued(&mut ws, 22, &agent.id).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].id.clone(), listed[0].text.as_str()),
        (prompt.clone(), "and add tests")
    );

    let Outcome::Success {
        output: CommandOutput::QueuedPrompt { prompt: edited },
    } = request(
        &mut ws,
        23,
        Command::UpdateQueuedPrompt {
            prompt: prompt.clone(),
            text: "and add unit tests".into(),
        },
    )
    .await
    else {
        panic!("expected QueuedPrompt");
    };
    assert_eq!(edited.text, "and add unit tests");

    send_request(
        &mut ws,
        RequestId(24),
        Command::RemoveQueuedPrompt { prompt },
    )
    .await;
    // Earlier changes (enqueue, edit) are pushed too; wait for the one that empties the queue.
    wait_done_and_event(&mut ws, RequestId(24), 5, |event| match event {
        Event::PromptQueueChanged {
            agent: changed,
            prompts,
        } if changed == agent.id && prompts.is_empty() => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(queued(&mut ws, 25, &agent.id).await, Vec::new());
}

#[tokio::test]
async fn queue_commands_reject_bad_ids_and_idle_send_now() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secret").await;
    let outcome = request(
        &mut ws,
        30,
        Command::RemoveQueuedPrompt {
            prompt: QueuedPromptId::new("not-a-uuid"),
        },
    )
    .await;
    let Outcome::Failure { error } = outcome else {
        panic!("expected a failure, got {outcome:?}");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);

    let outcome = request(
        &mut ws,
        31,
        Command::SendQueuedNow {
            agent: agent.id.clone(),
        },
    )
    .await;
    assert!(matches!(outcome, Outcome::Failure { .. }), "{outcome:?}");
}
