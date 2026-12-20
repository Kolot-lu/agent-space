//! Persist an accepted answer as a fact, a decision or a proposed rule.

use super::QuestionService;
use super::types::SaveAs;
use crate::AppResult;
use kas_domain::{
    MemoryKind, NewRecord, Question, RecordLink, RuleInput, RuleScope, RuleSource, Sender,
};

const TITLE_MAX: usize = 120;
const BODY_MAX: usize = 4000;

impl QuestionService {
    pub(super) async fn apply_save_as(
        &self,
        question: &Question,
        save_as: SaveAs,
    ) -> AppResult<()> {
        match save_as {
            SaveAs::Fact => self.remember_answer(question, MemoryKind::Fact).await,
            SaveAs::Decision => self.remember_answer(question, MemoryKind::Decision).await,
            SaveAs::Rule => self.propose_rule(question).await,
        }
    }

    async fn remember_answer(&self, question: &Question, kind: MemoryKind) -> AppResult<()> {
        let mut links = Vec::new();
        if let Some(task) = question.task() {
            links.push(RecordLink::Task(task));
        }
        let coordinator = self.coordinator_id(question.project()).await?;
        self.memory
            .remember(
                question.project(),
                Sender::Agent { id: coordinator },
                NewRecord {
                    kind,
                    title: clip(question.text(), TITLE_MAX),
                    body: qa_body(question),
                    tags: Vec::new(),
                    links,
                },
            )
            .await?;
        Ok(())
    }

    async fn propose_rule(&self, question: &Question) -> AppResult<()> {
        let coordinator = self.coordinator_id(question.project()).await?;
        self.rules
            .propose(
                question.project(),
                Sender::Agent { id: coordinator },
                RuleSource::Coordinator,
                RuleInput {
                    title: clip(question.text(), TITLE_MAX),
                    body: qa_body(question),
                    scope: RuleScope::Project,
                    tags: Vec::new(),
                    reason: Some("saved from a coordinator answer".into()),
                },
            )
            .await?;
        Ok(())
    }
}

fn qa_body(question: &Question) -> String {
    let answer = question
        .stored_answer()
        .map_or("", kas_domain::QuestionAnswer::text);
    clip(&format!("Q: {}\nA: {answer}", question.text()), BODY_MAX)
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}
