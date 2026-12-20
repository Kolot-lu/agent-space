//! [`MailboxNotifier`] and digest delivery through the real [`AgentService`].

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/live_graph.rs"]
mod live_graph;

use kas_app::{MailboxNotifier, MessageDeliverer};
use kas_domain::{MessageKind, Recipient, Sender};
use live_graph::{await_prompt_contains, live_graph, spawn_running, spawn_worker};
use std::sync::Arc;

#[tokio::test]
async fn notify_idle_delivers_prompt_immediately() {
    let g = live_graph("notifier-idle").await;
    let agent = spawn_worker(&g, "idle").await;
    let notifier = MailboxNotifier::new(Arc::clone(&g.mailbox), Arc::clone(&g.deps.agents));
    notifier
        .deliver_inbox_prompt(agent.id(), "command finished ok".into())
        .await
        .unwrap();
    await_prompt_contains(&g.connector, agent.id(), "command finished ok").await;
}

#[tokio::test]
async fn notify_paused_holds_until_resume_and_turn() {
    let g = live_graph("notifier-paused").await;
    let agent = spawn_running(&g, "busy").await;
    g.agents
        .pause(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    let before = g.connector.session(agent.id()).unwrap().record().prompts;
    let notifier = MailboxNotifier::new(Arc::clone(&g.mailbox), Arc::clone(&g.deps.agents));
    notifier
        .deliver_inbox_prompt(agent.id(), "command was killed by the user".into())
        .await
        .unwrap();
    assert_eq!(
        g.connector.session(agent.id()).unwrap().record().prompts,
        before
    );
    let unread = g.mailbox.inbox(agent.id(), true).await.unwrap();
    assert_eq!(unread.len(), 1);
    assert!(unread[0].body().contains("command was killed"));
    g.agents
        .resume(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    g.agents
        .send_input(kas_app::ProjectScope::Owner, agent.id(), "continue".into())
        .await
        .unwrap();
    g.connector
        .session(agent.id())
        .unwrap()
        .emit_turn_finished()
        .await;
    await_prompt_contains(&g.connector, agent.id(), "command was killed").await;
}

#[tokio::test]
async fn on_turn_finished_while_running_prompts_session() {
    let g = live_graph("notifier-running").await;
    let agent = spawn_running(&g, "runner").await;
    g.mailbox
        .send(
            kas_app::ProjectScope::Owner,
            g.project,
            Sender::User,
            Recipient::Agent { id: agent.id() },
            MessageKind::Note,
            "held".into(),
            "deliver on turn end".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        g.connector.session(agent.id()).unwrap().record().prompts,
        vec!["runner-turn".to_owned()]
    );
    g.mailbox.on_turn_finished(agent.id()).await.unwrap();
    await_prompt_contains(&g.connector, agent.id(), "deliver on turn end").await;
}
