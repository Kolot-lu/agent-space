//! Live steering into a running turn and the fallbacks to the queue.

use super::live_graph::{live_graph, spawn_running};
use super::{queued_texts, send_user, user_messages};
use kas_app::{PromptDelivery, SteerOutcome};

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
async fn steering_that_finds_no_turn_queues_instead() {
    let g = live_graph("steer-not-running").await;
    let agent = spawn_running(&g, "busy").await.id();
    let session = g.connector.session(agent).expect("session");
    session.set_steering(Some(SteerOutcome::NotRunning));
    let delivery = send_user(&g, agent, "late").await;
    assert!(matches!(
        delivery,
        PromptDelivery::QueuedForTurn { position: 1, .. }
    ));
    assert_eq!(session.record().steers, Vec::<String>::new());
    assert_eq!(queued_texts(&g, agent).await, vec!["late"]);
    assert_eq!(user_messages(&g, agent).await, Vec::<String>::new());
}

#[tokio::test]
async fn sessions_without_steering_queue() {
    let g = live_graph("steer-unsupported").await;
    let agent = spawn_running(&g, "busy").await.id();
    let delivery = send_user(&g, agent, "wait").await;
    assert!(matches!(delivery, PromptDelivery::QueuedForTurn { .. }));
}
