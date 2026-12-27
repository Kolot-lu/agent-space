//! The coordinator asks the user: one call, one group, one notification.

use super::QuestionService;
use super::types::{AskUserOutcome, AskedUser, UserQuestion};
use crate::{AppError, AppResult};
use kas_domain::{
    AgentId, AgentKind, NewQuestion, ProjectId, Question, QuestionAsk, QuestionGroupId, QuestionId,
    QuestionOption, question_fingerprint,
};
use std::collections::HashSet;

/// Most questions one call asks.
const PER_CALL: usize = 4;

/// What one question of the call turns into, decided before anything is written.
enum Step {
    /// The same text is already open.
    Join(Box<Question>, Vec<QuestionOption>, bool),
    /// The user answered it lately.
    Earlier(AskedUser),
    New(Box<Question>),
}

impl QuestionService {
    /// Puts 1 to 4 questions before the user without blocking. The answers arrive together
    /// as one mailbox message.
    ///
    /// # Errors
    /// The asker is not a coordinator, the call is empty or too large, a question repeats or
    /// is invalid, too many questions would be open, or storage failures.
    pub async fn ask_user(
        &self,
        asker: AgentId,
        questions: Vec<UserQuestion>,
    ) -> AppResult<AskUserOutcome> {
        let agent = self.load_agent(asker).await?;
        if agent.kind() != AgentKind::Coordinator {
            return Err(AppError::Validation(
                "only the coordinator asks the user".into(),
            ));
        }
        if questions.is_empty() || questions.len() > PER_CALL {
            return Err(AppError::Validation("ask 1 to 4 questions".into()));
        }
        let project = agent.project_id();
        let _writes = self.writes.lock().await;
        let steps = self.plan_user_call(project, asker, questions).await?;
        self.check_user_room(asker, &steps).await?;
        let group = QuestionGroupId::from_uuid(self.deps.ids.next_uuid());
        let mut results = Vec::with_capacity(steps.len());
        let mut reached = Vec::new();
        for (position, step) in (0..).zip(steps) {
            let ask = QuestionAsk {
                agent: asker,
                task: None,
                group,
                position,
                delivered_at: None,
            };
            let (mut question, offer, joined) = match step {
                Step::Earlier(answered) => {
                    results.push(answered);
                    continue;
                }
                Step::Join(question, options, multiple) => (question, (options, multiple), true),
                Step::New(question) => (question, (Vec::new(), false), false),
            };
            let at = self.deps.clock.now();
            question.offer(offer.0, offer.1, at)?;
            if !joined || question.ask_of(asker).is_none() {
                question.join(ask, at)?;
            }
            let newly = question.to_user(group, position, at)?;
            self.questions.save(&question).await?;
            self.publish(project, question.id());
            let id = question.id();
            results.push(if joined {
                AskedUser::Joined { id }
            } else {
                AskedUser::Filed { id }
            });
            if newly {
                reached.push(*question);
            }
        }
        self.announce_to_user(project, asker, &reached).await?;
        let others = self.others(project, asker).await?;
        Ok(AskUserOutcome {
            asked: results,
            others,
        })
    }

    async fn plan_user_call(
        &self,
        project: ProjectId,
        asker: AgentId,
        questions: Vec<UserQuestion>,
    ) -> AppResult<Vec<Step>> {
        let mut seen = HashSet::new();
        let mut steps = Vec::with_capacity(questions.len());
        for input in questions {
            let fingerprint = question_fingerprint(&input.text);
            if !seen.insert(fingerprint.clone()) {
                return Err(AppError::Validation("the same question twice".into()));
            }
            // Built even when it joins or was answered, so a bad call writes nothing.
            let at = self.deps.clock.now();
            let mut question = Question::new(
                QuestionId::from_uuid(self.deps.ids.next_uuid()),
                NewQuestion {
                    project,
                    task: None,
                    asker,
                    text: input.text,
                    context: input.context,
                    blocking: false,
                },
                at,
            )?;
            question.offer(input.options.clone(), input.multiple, at)?;
            if let Some(open) = self
                .questions
                .find_open_by_fingerprint(project, &fingerprint)
                .await?
            {
                steps.push(Step::Join(Box::new(open), input.options, input.multiple));
                continue;
            }
            let earlier = if input.ask_again {
                None
            } else {
                self.user_answered_lately(project, &fingerprint).await?
            };
            steps.push(earlier.map_or_else(|| Step::New(Box::new(question)), Step::Earlier));
        }
        Ok(steps)
    }

    async fn check_user_room(&self, asker: AgentId, steps: &[Step]) -> AppResult<()> {
        let held = self.questions.list_open_by_asker(asker).await?.len();
        let added = steps
            .iter()
            .filter(|step| match step {
                Step::New(_) => true,
                Step::Join(question, ..) => question.ask_of(asker).is_none(),
                Step::Earlier(_) => false,
            })
            .count();
        if added > 0 && held + added > self.policy.max_open_user as usize {
            return Err(AppError::Validation(
                "too many open questions for the user; withdraw some first".into(),
            ));
        }
        Ok(())
    }
}
