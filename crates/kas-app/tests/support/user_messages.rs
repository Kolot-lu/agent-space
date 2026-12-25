//! `UserMessage` texts on an agent's timeline, oldest first.

use kas_app::Deps;
use kas_domain::{AgentEventKind, AgentId};

pub(crate) async fn user_message_texts(deps: &Deps, agent: AgentId) -> Vec<String> {
    deps.event_log
        .tail(agent, 0, 500)
        .await
        .expect("tail")
        .into_iter()
        .filter_map(|event| match event.kind {
            AgentEventKind::UserMessage { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}
