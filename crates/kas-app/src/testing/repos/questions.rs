//! In-memory [`QuestionRepo`].

use crate::AppResult;
use crate::ports::QuestionRepo;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{
    AgentId, ProjectId, Question, QuestionGroupId, QuestionId, QuestionStatus, TaskId,
};
use std::collections::HashMap;
use std::sync::Mutex;
use time::OffsetDateTime;

/// In-memory question store.
#[derive(Default)]
pub struct FakeQuestionRepo {
    rows: Mutex<HashMap<QuestionId, Question>>,
}

impl FakeQuestionRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops every question of `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).retain(|_, question| question.project() != project);
    }

    fn matching(&self, keep: impl Fn(&Question) -> bool) -> Vec<Question> {
        lock(&self.rows)
            .values()
            .filter(|question| keep(question))
            .cloned()
            .collect()
    }
}

fn newest_first(rows: &mut [Question]) {
    sort_by_created_then_id(rows, Question::created_at, Question::id);
    rows.reverse();
}

fn oldest_first(rows: &mut [Question]) {
    sort_by_created_then_id(rows, Question::created_at, Question::id);
}

#[async_trait::async_trait]
impl QuestionRepo for FakeQuestionRepo {
    async fn save(&self, question: &Question) -> AppResult<()> {
        lock(&self.rows).insert(question.id(), question.clone());
        Ok(())
    }

    async fn get(&self, id: QuestionId) -> AppResult<Option<Question>> {
        let rows = lock(&self.rows);
        Ok(rows.get(&id).cloned())
    }

    async fn list_by_project(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Question>> {
        let mut items = self.matching(|question| {
            question.project() == project && (!open_only || question.is_open())
        });
        newest_first(&mut items);
        items.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(items)
    }

    async fn list_open_by_asker(&self, asker: AgentId) -> AppResult<Vec<Question>> {
        let mut items =
            self.matching(|question| question.is_open() && question.ask_of(asker).is_some());
        oldest_first(&mut items);
        Ok(items)
    }

    async fn list_by_task(&self, task: TaskId) -> AppResult<Vec<Question>> {
        let mut items = self.matching(|question| question.task() == Some(task));
        oldest_first(&mut items);
        Ok(items)
    }

    async fn find_answered_by_fingerprint(
        &self,
        project: ProjectId,
        fingerprint: &str,
        since: OffsetDateTime,
    ) -> AppResult<Option<Question>> {
        let mut items = self.matching(|question| {
            question.project() == project
                && question.status() == QuestionStatus::Answered
                && question.fingerprint() == fingerprint
                && question.answered_at().is_some_and(|at| at >= since)
        });
        items.sort_by(|left, right| {
            right
                .answered_at()
                .cmp(&left.answered_at())
                .then_with(|| right.id().cmp(&left.id()))
        });
        Ok(items.into_iter().next())
    }

    async fn find_open_by_fingerprint(
        &self,
        project: ProjectId,
        fingerprint: &str,
    ) -> AppResult<Option<Question>> {
        let mut items = self.matching(|question| {
            question.project() == project
                && question.is_open()
                && question.fingerprint() == fingerprint
        });
        oldest_first(&mut items);
        Ok(items.into_iter().next())
    }

    async fn list_by_group(&self, group: QuestionGroupId) -> AppResult<Vec<Question>> {
        let mut items =
            self.matching(|question| question.asks().iter().any(|ask| ask.group == group));
        oldest_first(&mut items);
        items.sort_by_key(|question| {
            question
                .asks()
                .iter()
                .find(|ask| ask.group == group)
                .map(|ask| ask.position)
        });
        Ok(items)
    }

    async fn list_undelivered(&self) -> AppResult<Vec<Question>> {
        let mut items = self.matching(|question| {
            !question.is_open() && question.asks().iter().any(|ask| ask.delivered_at.is_none())
        });
        oldest_first(&mut items);
        Ok(items)
    }
}
