//! Telling the agents who waited: a blocked call at once, everybody else with one mail
//! once nothing of their call is open. A mail that was not stored is sent after a restart.

use super::QuestionService;
use super::wait::WaitNotice;
use crate::{AppResult, ProjectScope};
use kas_domain::{
    AgentId, AnswerSource, MessageKind, Question, QuestionGroupId, QuestionStatus, Recipient,
    Sender,
};
use std::fmt::Write;

/// Characters of a question repeated in the mail with its answer.
const QUOTED_CHARS: usize = 300;

impl QuestionService {
    /// Like [`Self::settle`]. The outcome is stored by now, so a mail that fails is not the
    /// caller's error: it stays undelivered and the next start sends it.
    pub(super) async fn settle_or_log(&self, question: &mut Question) {
        if let Err(err) = self.settle(question).await {
            tracing::warn!(question = %question.id(), %err, "the outcome was not delivered yet");
        }
    }

    /// Tells everybody who waits for the closed `question`.
    async fn settle(&self, question: &mut Question) -> AppResult<()> {
        let _delivery = self.delivery.lock().await;
        let notice = match question.stored_answer() {
            Some(answer) => WaitNotice::Answer(answer.clone()),
            None => WaitNotice::Closed(question.status()),
        };
        let at = self.deps.clock.now();
        let mut heard = false;
        for ask in question.asks() {
            if self.notify_waiter(question.id(), ask.agent, notice.clone()) {
                question.mark_delivered(ask.agent, at);
                heard = true;
            }
        }
        if heard {
            self.questions.save(question).await?;
        }
        for ask in question.asks() {
            if ask.delivered_at.is_none() {
                self.deliver_locked(ask.group, ask.agent).await?;
            }
        }
        Ok(())
    }

    /// Sends what `agent` is still owed for `group`, if nothing of it is open.
    pub(super) async fn deliver_group(
        &self,
        group: QuestionGroupId,
        agent: AgentId,
    ) -> AppResult<()> {
        let _delivery = self.delivery.lock().await;
        self.deliver_locked(group, agent).await
    }

    /// Mails outcomes that a crash or a failed send left behind.
    pub(super) async fn deliver_outstanding(&self) -> AppResult<()> {
        for question in self.questions.list_undelivered().await? {
            for ask in question.asks() {
                if ask.delivered_at.is_some() {
                    continue;
                }
                if let Err(err) = self.deliver_group(ask.group, ask.agent).await {
                    tracing::warn!(%err, "answers not delivered yet");
                }
            }
        }
        Ok(())
    }

    async fn deliver_locked(&self, group: QuestionGroupId, agent: AgentId) -> AppResult<()> {
        let held = self.questions.list_by_group(group).await?;
        if held.iter().any(Question::is_open) {
            return Ok(());
        }
        let mut due: Vec<Question> = held
            .into_iter()
            .filter(|question| {
                question
                    .ask_of(agent)
                    .is_some_and(|ask| ask.delivered_at.is_none())
            })
            .collect();
        if due.is_empty() {
            return Ok(());
        }
        // A removed agent has no inbox; its answers count as delivered.
        let owner = self.deps.agents.get(agent).await?;
        if owner.is_some_and(|agent| !agent.is_removed()) {
            self.send_outcome(agent, &due).await?;
        }
        let at = self.deps.clock.now();
        for question in &mut due {
            question.mark_delivered(agent, at);
            self.questions.save(question).await?;
        }
        Ok(())
    }

    async fn send_outcome(&self, agent: AgentId, due: &[Question]) -> AppResult<()> {
        let Some(first) = due.first() else {
            return Ok(());
        };
        let project = first.project();
        let coordinator = self.coordinator_id(project).await.ok();
        let relay = coordinator
            .filter(|id| *id != agent)
            .map_or(Sender::System, |id| Sender::Agent { id });
        // One answer the coordinator gave a worker stays the plain mail it always was.
        let (from, subject, body, reply_to) = match due {
            [question] if relayed(question).is_some() => (
                relay,
                "answer",
                relayed(question).unwrap_or_default().to_owned(),
                question
                    .inbox_message()
                    .filter(|_| question.asker() == agent),
            ),
            _ => {
                let from_user = due.iter().all(|question| relayed(question).is_none());
                (
                    if from_user { Sender::User } else { relay },
                    if from_user {
                        "answer from the user"
                    } else {
                        "answers to your questions"
                    },
                    outcome_body(due),
                    None,
                )
            }
        };
        self.mailbox
            .send(
                ProjectScope::Project(project),
                project,
                from,
                Recipient::Agent { id: agent },
                MessageKind::Answer,
                subject.into(),
                body,
                reply_to,
            )
            .await?;
        Ok(())
    }
}

/// The text of an answer that did not come from the user.
fn relayed(question: &Question) -> Option<&str> {
    question
        .stored_answer()
        .filter(|answer| *answer.source() != AnswerSource::User)
        .map(kas_domain::QuestionAnswer::text)
}

/// One block per question, keeping what the user chose, what they wrote and what they
/// dismissed apart.
fn outcome_body(due: &[Question]) -> String {
    let mut body = String::new();
    for (number, question) in (1..).zip(due) {
        let quoted: String = question.text().chars().take(QUOTED_CHARS).collect();
        let _ = writeln!(body, "{number}. {quoted} (question {})", question.id());
        let Some(answer) = question.stored_answer() else {
            let how = if question.status() == QuestionStatus::Expired {
                "expired"
            } else {
                "dismissed"
            };
            let _ = writeln!(body, "{how} without an answer. This is not a yes.");
            continue;
        };
        if *answer.source() != AnswerSource::User {
            let _ = writeln!(body, "answer: {}", answer.text());
            continue;
        }
        let chosen: Vec<&str> = answer
            .chosen()
            .iter()
            .filter_map(|index| question.options().get(usize::try_from(*index).ok()?))
            .map(|option| option.label.as_str())
            .collect();
        if !chosen.is_empty() {
            let _ = writeln!(body, "chosen: {}", chosen.join(", "));
        }
        // An answer stored before the two were kept apart has its words in the text.
        let own = answer
            .own_text()
            .or_else(|| chosen.is_empty().then(|| answer.text()));
        if let Some(own) = own {
            let _ = writeln!(body, "own text: {own}");
        }
    }
    body.trim_end().to_owned()
}
