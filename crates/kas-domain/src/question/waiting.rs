//! Who waits for a question's answer.
//!
//! Several agents can wait for one question. Each holds it in its own group: the questions
//! of one call, whose answers reach that agent together.

use super::{Question, QuestionStatus};
use crate::{AgentId, DomainError, QuestionGroupId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// One agent waiting for a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionAsk {
    /// Who waits.
    pub agent: AgentId,
    /// Task the agent asked for; closing it takes the agent off.
    pub task: Option<TaskId>,
    /// The call this agent asked the question in.
    pub group: QuestionGroupId,
    /// Place of the question within that call.
    pub position: u32,
    /// When the outcome reached the agent.
    pub delivered_at: Option<OffsetDateTime>,
}

impl Question {
    /// Everybody waiting, the first asker first. A question stored before this list
    /// existed is waited for by its asker alone, in a group of its own; if it is closed,
    /// its outcome was delivered then.
    #[must_use]
    pub fn asks(&self) -> Vec<QuestionAsk> {
        self.asks.clone().unwrap_or_else(|| {
            vec![QuestionAsk {
                agent: self.asker,
                task: self.task,
                group: QuestionGroupId::from_uuid(self.id.as_uuid()),
                position: 0,
                delivered_at: (!self.status.is_open()).then_some(self.updated_at),
            }]
        })
    }

    /// Writes the list down before the question closes, so nobody counts as told.
    pub(super) fn keep_asks(&mut self) {
        self.asks = Some(self.asks());
    }

    /// The entry of `agent`, when it waits.
    #[must_use]
    pub fn ask_of(&self, agent: AgentId) -> Option<QuestionAsk> {
        self.asks().into_iter().find(|ask| ask.agent == agent)
    }

    /// Adds `ask`, or replaces the entry of the same agent.
    ///
    /// # Errors
    /// [`DomainError::InvalidTransition`] when the question is closed.
    pub fn join(&mut self, ask: QuestionAsk, at: OffsetDateTime) -> Result<(), DomainError> {
        self.require_open("join")?;
        let mut asks = self.asks();
        match asks.iter_mut().find(|held| held.agent == ask.agent) {
            Some(held) => *held = ask,
            None => asks.push(ask),
        }
        self.asks = Some(asks);
        self.updated_at = at;
        Ok(())
    }

    /// Takes `agent` off. Returns its entry, `None` when it did not wait.
    pub fn leave(&mut self, agent: AgentId, at: OffsetDateTime) -> Option<QuestionAsk> {
        let mut asks = self.asks();
        let index = asks.iter().position(|ask| ask.agent == agent)?;
        let left = asks.remove(index);
        self.asks = Some(asks);
        self.updated_at = at;
        Some(left)
    }

    /// True when nobody waits any more.
    #[must_use]
    pub fn unwanted(&self) -> bool {
        self.asks().is_empty()
    }

    /// The call that put the question before the user, and its place in it. `None` for a
    /// question escalated on its own.
    #[must_use]
    pub const fn user_place(&self) -> Option<(QuestionGroupId, u32)> {
        match self.user_group {
            Some(group) => Some((group, self.user_position)),
            None => None,
        }
    }

    /// Puts the question before the user as part of a call. `true` when it was not there
    /// yet.
    ///
    /// # Errors
    /// [`DomainError::InvalidTransition`] when the question is closed.
    pub fn to_user(
        &mut self,
        group: QuestionGroupId,
        position: u32,
        at: OffsetDateTime,
    ) -> Result<bool, DomainError> {
        self.require_open("to_user")?;
        if self.status != QuestionStatus::Open {
            return Ok(false);
        }
        self.escalate(None, at)?;
        self.user_group = Some(group);
        self.user_position = position;
        Ok(true)
    }

    /// Records that `agent` received the outcome.
    pub fn mark_delivered(&mut self, agent: AgentId, at: OffsetDateTime) {
        let mut asks = self.asks();
        for ask in asks.iter_mut().filter(|ask| ask.agent == agent) {
            ask.delivered_at = Some(at);
        }
        self.asks = Some(asks);
    }
}
