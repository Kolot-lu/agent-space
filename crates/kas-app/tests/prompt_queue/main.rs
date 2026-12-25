//! Messages sent while an agent works: the queue, live steering and delivery order.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../support/live_graph.rs"]
mod live_graph;
#[path = "../support/user_messages.rs"]
mod user_messages;

mod order;
mod queue;
mod steer;

use kas_app::{ProjectScope, PromptDelivery};
use kas_domain::{AgentEventKind, AgentId, StopReason};
use live_graph::LiveGraph;
use std::time::Duration;

/// Sends user text through the UI path.
async fn send_user(g: &LiveGraph, agent: AgentId, text: &str) -> PromptDelivery {
    g.agents
        .send_user_input(ProjectScope::Owner, agent, text.to_owned(), Vec::new())
        .await
        .expect("send_user_input")
}

/// Texts of the agent's queued prompts, oldest first.
async fn queued_texts(g: &LiveGraph, agent: AgentId) -> Vec<String> {
    g.agents
        .queued_prompts(ProjectScope::Owner, agent)
        .await
        .expect("queued")
        .iter()
        .map(|prompt| prompt.text().to_owned())
        .collect()
}

/// Texts of the agent's `UserMessage` timeline events.
async fn user_messages(g: &LiveGraph, agent: AgentId) -> Vec<String> {
    user_messages::user_message_texts(&g.deps, agent).await
}

fn prompts(g: &LiveGraph, agent: AgentId) -> Vec<String> {
    g.connector
        .session(agent)
        .expect("session")
        .record()
        .prompts
}

async fn finish_turn(g: &LiveGraph, agent: AgentId, stop_reason: StopReason) {
    g.connector
        .session(agent)
        .expect("session")
        .emit(AgentEventKind::TurnFinished { stop_reason })
        .await;
}

/// Lets detached after-turn work run, then returns.
async fn settle() {
    tokio::time::sleep(Duration::from_millis(100)).await;
}
