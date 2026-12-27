//! [`MailboxNotifier`] and digest delivery through the real [`AgentService`].

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/live_graph.rs"]
mod live_graph;

use kas_app::{MailboxNotifier, MessageDeliverer, ProjectScope};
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
        .pause(ProjectScope::Owner, agent.id())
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
        .resume(ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    g.agents
        .send_input(ProjectScope::Owner, agent.id(), "continue".into())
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
            ProjectScope::Owner,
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

#[tokio::test]
async fn the_onboarding_note_arrives_whole() {
    let g = live_graph("notifier-onboarding").await;
    let agent = spawn_worker(&g, "lead").await;
    let notifier = MailboxNotifier::new(Arc::clone(&g.mailbox), Arc::clone(&g.deps.agents));
    let checklist = kas_app::prompts::ONBOARDING;
    notifier
        .deliver_inbox_prompt(agent.id(), format!("onboarding 1: 1 repos\n\n{checklist}"))
        .await
        .unwrap();
    await_prompt_contains(&g.connector, agent.id(), "set_repo_access").await;
    await_prompt_contains(&g.connector, agent.id(), checklist.trim_end()).await;
}

#[tokio::test]
async fn a_failed_command_digest_arrives_whole() {
    let g = live_graph("notifier-digest").await;
    let agent = spawn_worker(&g, "runner").await;
    let notifier = MailboxNotifier::new(Arc::clone(&g.mailbox), Arc::clone(&g.deps.agents));
    let digest = kas_domain::render_digest(&kas_domain::CommandDigest {
        status_line: "cargo test exited 101".into(),
        progress: Some("412 passed, 20 failed".into()),
        failures: (0..20)
            .map(|n| format!("suite::long_failing_test_{n}"))
            .collect(),
        error_lines: vec![(7, "error: assertion failed".into())],
        tail: vec!["error: test run failed".into()],
        total_lines: 900,
        more_hint: "Full log: search_command_output".into(),
    });
    notifier
        .deliver_inbox_prompt(agent.id(), digest.clone())
        .await
        .unwrap();
    await_prompt_contains(&g.connector, agent.id(), digest.trim_end()).await;
}
