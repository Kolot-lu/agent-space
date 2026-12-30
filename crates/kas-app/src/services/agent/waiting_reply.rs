//! A coordinator's turn that ends with a question to the user in plain text: the question
//! service files it, so it reaches "Needs you" with a notification.

use super::delivery::AgentEventSink;
use super::{AgentService, lock};
use crate::Deps;
use crate::services::QuestionService;
use kas_domain::{AgentEventKind, AgentId, AgentKind, merge_text_chunks};
use std::sync::Arc;
use time::OffsetDateTime;

/// Most stored events one look at the end of a turn reads.
const WINDOW: usize = 4000;

/// What a turn said last, and when it began.
struct TurnTail {
    reply: Option<String>,
    /// When the turn's first event came.
    started: Option<OffsetDateTime>,
}

impl AgentService {
    /// Binds the question service that files a coordinator's closing question.
    pub fn bind_questions(&self, questions: &Arc<QuestionService>) {
        *lock(&self.questions) = Some(Arc::downgrade(questions));
    }

    /// The user wrote to the coordinator: whatever it waited for in plain text is answered.
    pub(super) async fn user_replied_to(&self, id: AgentId) {
        let Some(questions) = lock(&self.questions)
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
        else {
            return;
        };
        if let Err(err) = questions.close_waiting_replies(id).await {
            tracing::warn!(agent_id = %id, %err, "closing the coordinator's waiting item failed");
        }
    }
}

impl AgentEventSink {
    /// Called when a turn ended on its own. Detached from the event stream.
    pub(super) fn after_coordinator_turn(&self) {
        let Some(questions) = lock(&self.questions)
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
        else {
            return;
        };
        let deps = self.deps.clone();
        let agent_id = self.agent_id;
        tokio::spawn(async move {
            let is_coordinator = deps
                .agents
                .get(agent_id)
                .await
                .ok()
                .flatten()
                .is_some_and(|agent| agent.kind() == AgentKind::Coordinator);
            if !is_coordinator {
                return;
            }
            let tail = turn_tail(&deps, agent_id).await;
            let Some(started) = tail.started else {
                return;
            };
            if let Err(err) = questions
                .coordinator_turn_ended(agent_id, tail.reply.as_deref(), started)
                .await
            {
                tracing::warn!(%agent_id, %err, "checking the coordinator's last reply failed");
            }
        });
    }
}

async fn turn_tail(deps: &Deps, agent: AgentId) -> TurnTail {
    let none = TurnTail {
        reply: None,
        started: None,
    };
    let Ok(Some(last)) = deps.event_log.last_seq(agent).await else {
        return none;
    };
    let after = last.saturating_sub(WINDOW as u64);
    let Ok(raw) = deps.event_log.tail(agent, after, WINDOW).await else {
        return none;
    };
    let events = merge_text_chunks(raw);
    // The turn is what follows the turn before it.
    let mut turn: Vec<_> = events
        .iter()
        .rev()
        .skip_while(|event| matches!(event.kind, AgentEventKind::TurnFinished { .. }))
        .take_while(|event| !matches!(event.kind, AgentEventKind::TurnFinished { .. }))
        .collect();
    turn.reverse();
    // Thoughts and bookkeeping after the reply do not make it any less the last thing said.
    let reply = turn
        .iter()
        .rev()
        .find(|event| {
            !matches!(
                event.kind,
                AgentEventKind::Thought { .. }
                    | AgentEventKind::Usage { .. }
                    | AgentEventKind::ContextUsage { .. }
                    | AgentEventKind::Plan { .. }
            )
        })
        .and_then(|event| match &event.kind {
            AgentEventKind::AssistantText { text } => Some(text.clone()),
            _ => None,
        });
    TurnTail {
        reply,
        started: turn.first().map(|event| event.at),
    }
}
