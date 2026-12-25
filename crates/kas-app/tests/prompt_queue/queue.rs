//! Queueing behind a running turn, editing, and Stop keeping the queue.

use super::live_graph::{await_prompt_contains, live_graph, spawn_running, spawn_worker};
use super::{finish_turn, prompts, queued_texts, send_user, settle, user_messages};
use kas_app::{AppError, AppEvent, ProjectScope, PromptDelivery};
use kas_domain::StopReason;
use std::time::Duration;

#[tokio::test]
async fn messages_wait_for_the_turn_and_go_out_joined() {
    let g = live_graph("queue-joined").await;
    let agent = spawn_running(&g, "busy").await.id();
    let first = send_user(&g, agent, "one").await;
    let second = send_user(&g, agent, "two").await;
    assert!(matches!(
        first,
        PromptDelivery::QueuedForTurn { position: 1, .. }
    ));
    assert!(matches!(
        second,
        PromptDelivery::QueuedForTurn { position: 2, .. }
    ));
    assert_eq!(prompts(&g, agent), vec!["busy-turn".to_owned()]);
    assert!(
        user_messages(&g, agent).await.is_empty(),
        "recorded only on delivery"
    );
    assert_eq!(queued_texts(&g, agent).await, vec!["one", "two"]);

    finish_turn(&g, agent, StopReason::EndTurn).await;
    await_prompt_contains(&g.connector, agent, "one\n\ntwo").await;
    assert_eq!(user_messages(&g, agent).await, vec!["one", "two"]);
    assert_eq!(queued_texts(&g, agent).await, Vec::<String>::new());
}

#[tokio::test]
async fn queue_changes_are_published() {
    let g = live_graph("queue-events").await;
    let agent = spawn_running(&g, "busy").await.id();
    let mut events = g.deps.bus.subscribe();
    send_user(&g, agent, "note").await;
    let published = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let Some(AppEvent::PromptQueueChanged { agent: id, items }) = events.next().await
                && id == agent
            {
                return items;
            }
        }
    })
    .await
    .expect("queue event");
    assert_eq!(published.len(), 1);
    assert_eq!(published[0].text(), "note");
}

#[tokio::test]
async fn edited_and_removed_prompts_are_sent_as_left() {
    let g = live_graph("queue-edit").await;
    let agent = spawn_running(&g, "busy").await.id();
    let PromptDelivery::QueuedForTurn { id: keep, .. } = send_user(&g, agent, "draft").await else {
        panic!("expected queued");
    };
    let PromptDelivery::QueuedForTurn { id: drop_id, .. } = send_user(&g, agent, "drop me").await
    else {
        panic!("expected queued");
    };
    g.agents
        .update_queued_prompt(ProjectScope::Owner, keep, "final text".into())
        .await
        .expect("edit");
    g.agents
        .remove_queued_prompt(ProjectScope::Owner, drop_id)
        .await
        .expect("remove");
    let blank = g
        .agents
        .update_queued_prompt(ProjectScope::Owner, keep, "  ".into())
        .await;
    assert!(matches!(blank, Err(AppError::Domain(_))));
    finish_turn(&g, agent, StopReason::EndTurn).await;
    await_prompt_contains(&g.connector, agent, "final text").await;
    let sent = prompts(&g, agent);
    assert!(
        !sent.iter().any(|text| text.contains("drop me")),
        "{sent:?}"
    );
    let gone = g
        .agents
        .remove_queued_prompt(ProjectScope::Owner, keep)
        .await;
    assert!(matches!(gone, Err(AppError::NotFound { .. })));
}

#[tokio::test]
async fn stop_keeps_the_queue_until_the_user_sends() {
    let g = live_graph("queue-stop").await;
    let agent = spawn_running(&g, "busy").await.id();
    send_user(&g, agent, "after stop").await;
    finish_turn(&g, agent, StopReason::Cancelled).await;
    settle().await;
    assert_eq!(prompts(&g, agent), vec!["busy-turn".to_owned()]);
    assert_eq!(queued_texts(&g, agent).await, vec!["after stop"]);

    let delivery = g
        .agents
        .send_queued_now(ProjectScope::Owner, agent)
        .await
        .expect("send now");
    assert_eq!(delivery, PromptDelivery::Sent);
    await_prompt_contains(&g.connector, agent, "after stop").await;
    assert_eq!(queued_texts(&g, agent).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_new_message_after_stop_takes_the_queue_with_it() {
    let g = live_graph("queue-flush").await;
    let agent = spawn_running(&g, "busy").await.id();
    send_user(&g, agent, "queued").await;
    finish_turn(&g, agent, StopReason::Cancelled).await;
    settle().await;
    assert_eq!(send_user(&g, agent, "new").await, PromptDelivery::Sent);
    await_prompt_contains(&g.connector, agent, "queued\n\nnew").await;
    assert_eq!(user_messages(&g, agent).await, vec!["queued", "new"]);
}

#[tokio::test]
async fn clear_empties_the_queue_and_send_now_needs_one() {
    let g = live_graph("queue-clear").await;
    let agent = spawn_running(&g, "busy").await.id();
    send_user(&g, agent, "a").await;
    send_user(&g, agent, "b").await;
    let busy = g.agents.send_queued_now(ProjectScope::Owner, agent).await;
    assert!(matches!(busy, Err(AppError::Validation(_))));
    g.agents
        .clear_prompt_queue(ProjectScope::Owner, agent)
        .await
        .expect("clear");
    assert_eq!(queued_texts(&g, agent).await, Vec::<String>::new());
    let idle = spawn_worker(&g, "idle").await.id();
    let empty = g.agents.send_queued_now(ProjectScope::Owner, idle).await;
    assert!(matches!(empty, Err(AppError::Validation(_))));
}
