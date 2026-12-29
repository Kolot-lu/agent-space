//! Live steering into a running turn and the fallbacks to the queue.

use super::live_graph::{live_graph, spawn_running};
use super::{finish_turn, prompts, queued_texts, send_user, settle, user_messages};
use kas_app::{PromptDelivery, SteerOutcome};
use kas_domain::{AgentStatus, StopReason};
use std::time::Duration;

#[tokio::test]
async fn steering_session_takes_the_message_into_the_running_turn() {
    let g = live_graph("steer-injected").await;
    let agent = spawn_running(&g, "busy").await.id();
    let session = g.connector.session(agent).expect("session");
    session.set_steering(Some(SteerOutcome::Injected));
    assert_eq!(send_user(&g, agent, "nudge").await, PromptDelivery::Steered);
    assert_eq!(session.record().steers, vec!["nudge".to_owned()]);
    assert_eq!(session.record().prompts, vec!["busy-turn".to_owned()]);
    assert_eq!(user_messages(&g, agent).await, vec!["nudge"]);
    assert_eq!(queued_texts(&g, agent).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_message_for_a_turn_that_is_ending_goes_out_once_it_ended() {
    let g = live_graph("steer-ending").await;
    let agent = spawn_running(&g, "busy").await.id();
    let session = g.connector.session(agent).expect("session");
    session.set_steering(Some(SteerOutcome::NotRunning));
    tokio::time::pause();
    let (delivery, ()) = tokio::join!(send_user(&g, agent, "late"), async {
        settle().await;
        assert_eq!(
            prompts(&g, agent),
            vec!["busy-turn"],
            "the turn is not over"
        );
        finish_turn(&g, agent, StopReason::EndTurn).await;
    });
    assert_eq!(delivery, PromptDelivery::Sent);
    settle().await;
    assert_eq!(prompts(&g, agent), vec!["busy-turn", "late"]);
    assert_eq!(queued_texts(&g, agent).await, Vec::<String>::new());
    assert_eq!(user_messages(&g, agent).await, vec!["late"]);
}

#[tokio::test]
async fn a_message_for_a_turn_that_never_ends_goes_out_with_the_waiting_ones() {
    let g = live_graph("steer-stale").await;
    let agent = spawn_running(&g, "busy").await.id();
    let session = g.connector.session(agent).expect("session");
    send_user(&g, agent, "early").await;
    session.set_steering(Some(SteerOutcome::NotRunning));
    tokio::time::pause();
    assert_eq!(send_user(&g, agent, "late").await, PromptDelivery::Sent);
    settle().await;
    assert_eq!(prompts(&g, agent), vec!["busy-turn", "early\n\nlate"]);
    assert_eq!(queued_texts(&g, agent).await, Vec::<String>::new());
    assert_eq!(user_messages(&g, agent).await, vec!["early", "late"]);
    let stored = g.deps.agents.get(agent).await.unwrap().unwrap();
    assert_eq!(stored.status(), &AgentStatus::Running);
}

#[tokio::test]
async fn two_messages_past_a_turn_that_never_ends_each_go_out_once() {
    let g = live_graph("steer-stale-twice").await;
    let agent = spawn_running(&g, "busy").await.id();
    let session = g.connector.session(agent).expect("session");
    session.set_steering(Some(SteerOutcome::NotRunning));
    let accept = session.hold_next_prompt();
    tokio::time::pause();
    tokio::join!(
        send_user(&g, agent, "one"),
        send_user(&g, agent, "two"),
        async {
            // Both have given up on the turn end; one prompt is still on its way.
            tokio::time::sleep(Duration::from_secs(30)).await;
            accept.notify_one();
        }
    );
    settle().await;
    let sent = prompts(&g, agent)[1..].join("\n\n");
    let mut sent: Vec<&str> = sent.split("\n\n").collect();
    sent.sort_unstable();
    assert_eq!(sent, vec!["one", "two"]);
    assert_eq!(queued_texts(&g, agent).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_message_the_open_turn_refuses_stays_queued() {
    let g = live_graph("steer-refused").await;
    let agent = spawn_running(&g, "busy").await.id();
    let session = g.connector.session(agent).expect("session");
    session.set_steering(Some(SteerOutcome::NotRunning));
    session.fail_next_prompt();
    tokio::time::pause();
    let delivery = send_user(&g, agent, "late").await;
    assert!(matches!(
        delivery,
        PromptDelivery::QueuedForTurn { position: 1, .. }
    ));
    assert_eq!(prompts(&g, agent), vec!["busy-turn"]);
    assert_eq!(queued_texts(&g, agent).await, vec!["late"]);
    finish_turn(&g, agent, StopReason::EndTurn).await;
    settle().await;
    assert_eq!(prompts(&g, agent), vec!["busy-turn", "late"]);
    assert_eq!(user_messages(&g, agent).await, vec!["late"]);
}

#[tokio::test]
async fn sessions_without_steering_queue() {
    let g = live_graph("steer-unsupported").await;
    let agent = spawn_running(&g, "busy").await.id();
    let delivery = send_user(&g, agent, "wait").await;
    assert!(matches!(delivery, PromptDelivery::QueuedForTurn { .. }));
}
