//! Delivery order: the queue before mail, agent input, and the turn-start race.

use super::live_graph::{await_prompt_contains, live_graph, spawn_running, spawn_worker};
use super::{finish_turn, prompts, queued_texts, send_user, settle, user_messages};
use kas_app::{ProjectScope, PromptDelivery};
use kas_domain::{MessageKind, Recipient, Sender, StopReason};

#[tokio::test]
async fn queued_prompts_go_before_mail_and_mail_follows_the_next_turn() {
    let g = live_graph("order-mail").await;
    let agent = spawn_running(&g, "busy").await.id();
    g.mailbox
        .send(
            ProjectScope::Owner,
            g.project,
            Sender::User,
            Recipient::Agent { id: agent },
            MessageKind::Note,
            "note".into(),
            "mail body".into(),
            None,
        )
        .await
        .expect("mail");
    send_user(&g, agent, "user first").await;
    finish_turn(&g, agent, StopReason::EndTurn).await;
    await_prompt_contains(&g.connector, agent, "user first").await;
    settle().await;
    assert!(
        !prompts(&g, agent)
            .iter()
            .any(|text| text.contains("mail body"))
    );
    finish_turn(&g, agent, StopReason::EndTurn).await;
    await_prompt_contains(&g.connector, agent, "mail body").await;
}

#[tokio::test]
async fn agent_input_is_queued_without_a_user_message() {
    let g = live_graph("order-agent").await;
    let agent = spawn_running(&g, "busy").await.id();
    let delivery = g
        .agents
        .send_or_queue(ProjectScope::Owner, agent, "from the coordinator".into())
        .await
        .expect("send_or_queue");
    assert!(matches!(delivery, PromptDelivery::QueuedForTurn { .. }));
    finish_turn(&g, agent, StopReason::EndTurn).await;
    await_prompt_contains(&g.connector, agent, "from the coordinator").await;
    assert_eq!(user_messages(&g, agent).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_prompt_refused_as_busy_waits_and_is_shown_once() {
    let g = live_graph("order-race").await;
    let agent = spawn_worker(&g, "idle").await.id();
    g.connector
        .session(agent)
        .expect("session")
        .fail_next_prompt();
    let delivery = send_user(&g, agent, "raced").await;
    assert!(matches!(delivery, PromptDelivery::QueuedForTurn { .. }));
    assert_eq!(queued_texts(&g, agent).await, vec!["raced"]);
    assert_eq!(user_messages(&g, agent).await, vec!["raced"]);
    // The turn that won the race ends; the waiting message goes out without a second record.
    finish_turn(&g, agent, StopReason::EndTurn).await;
    await_prompt_contains(&g.connector, agent, "raced").await;
    assert_eq!(user_messages(&g, agent).await, vec!["raced"]);
}
