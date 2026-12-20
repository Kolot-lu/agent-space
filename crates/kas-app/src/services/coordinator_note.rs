//! Deliver one inbox note to a project's coordinator agent.

use crate::ports::{AgentRepo, MessageDeliverer};
use kas_domain::{AgentKind, ProjectId};

/// Sends `body` to the project's coordinator. Missing coordinator or delivery
/// failure is logged and ignored so background checks never fail the caller.
pub(crate) async fn note_coordinator(
    agents: &dyn AgentRepo,
    deliverer: &dyn MessageDeliverer,
    project: ProjectId,
    body: String,
    context: &'static str,
) {
    let Ok(list) = agents.list_by_project(project).await else {
        return;
    };
    let Some(coord) = list
        .into_iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
    else {
        return;
    };
    let agent = coord.id();
    if let Err(err) = deliverer.deliver_inbox_prompt(agent, body).await {
        tracing::warn!(%agent, %err, "{context} note delivery failed");
    }
}
