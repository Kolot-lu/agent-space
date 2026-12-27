//! SQLite [`QuestionRepo`](kas_app::ports::QuestionRepo).

use crate::codec::{time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{
    blocking, decode_optional_payload, execute_unit, get_payload_by_id, query_payloads, sql_limit,
};
use kas_app::ports::QuestionRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{AgentId, ProjectId, Question, QuestionGroupId, QuestionId, TaskId};
use rusqlite::params;
use time::OffsetDateTime;

/// Who waits for a question: `?1` question, `?2` project, `?3` the rows as
/// [`asks_json`] writes them. The `WHERE` lets an import append its `ON CONFLICT` clause.
pub(crate) const INSERT_ASKS: &str = "INSERT INTO question_asks
    (question_id, project_id, agent_id, task_id, group_id, position, delivered_at)
    SELECT ?1, ?2, value ->> 0, value ->> 1, value ->> 2, value ->> 3, value ->> 4
    FROM json_each(?3) WHERE true";

/// The waiting agents of `question` as [`INSERT_ASKS`] reads them.
pub(crate) fn asks_json(question: &Question) -> AppResult<String> {
    let rows = question
        .asks()
        .into_iter()
        .map(|ask| {
            let delivered = ask.delivered_at.map(time_to_nanos).transpose()?;
            Ok((
                ask.agent.to_string(),
                ask.task.map(|task| task.to_string()),
                ask.group.to_string(),
                ask.position,
                delivered,
            ))
        })
        .collect::<Result<Vec<_>, StoreError>>()
        .map_err(AppError::from)?;
    to_json(&rows).map_err(AppError::from)
}

/// SQLite-backed question store.
#[derive(Clone)]
pub struct SqliteQuestionRepo {
    db: Db,
}

impl SqliteQuestionRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl QuestionRepo for SqliteQuestionRepo {
    async fn save(&self, question: &Question) -> AppResult<()> {
        let id = question.id().to_string();
        let project = question.project().to_string();
        let asker = question.asker().to_string();
        let task = question.task().map(|id| id.to_string());
        let status = question.status().name().to_owned();
        let fingerprint = question.fingerprint().to_owned();
        let created_at = time_to_nanos(question.created_at()).map_err(AppError::from)?;
        let answered_at = question
            .answered_at()
            .map(time_to_nanos)
            .transpose()
            .map_err(AppError::from)?;
        let payload = to_json(question).map_err(AppError::from)?;
        let asks = asks_json(question)?;
        blocking(&self.db, move |conn| {
            let tx = conn.unchecked_transaction().map_err(StoreError::from)?;
            execute_unit(
                &tx,
                "INSERT INTO questions (
                    id, project_id, asker_id, task_id, status, fingerprint,
                    created_at, answered_at, payload
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    asker_id = excluded.asker_id,
                    task_id = excluded.task_id,
                    status = excluded.status,
                    fingerprint = excluded.fingerprint,
                    created_at = excluded.created_at,
                    answered_at = excluded.answered_at,
                    payload = excluded.payload",
                params![
                    id,
                    project,
                    asker,
                    task,
                    status,
                    fingerprint,
                    created_at,
                    answered_at,
                    payload
                ],
            )?;
            execute_unit(
                &tx,
                "DELETE FROM question_asks WHERE question_id = ?1",
                params![id],
            )?;
            execute_unit(&tx, INSERT_ASKS, params![id, project, asks])?;
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn get(&self, id: QuestionId) -> AppResult<Option<Question>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            decode_optional_payload(get_payload_by_id(conn, "questions", &key)?)
        })
        .await
    }

    async fn list_by_project(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Question>> {
        let project_key = project.to_string();
        let cap = sql_limit(usize::try_from(limit).unwrap_or(usize::MAX));
        let only_open = i64::from(open_only);
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM questions
                 WHERE project_id = ?1
                   AND (?2 = 0 OR status IN ('open', 'escalated'))
                 ORDER BY created_at DESC, id DESC
                 LIMIT ?3",
                params![project_key, only_open, cap],
            )
        })
        .await
    }

    async fn list_open_by_asker(&self, asker: AgentId) -> AppResult<Vec<Question>> {
        let asker = asker.to_string();
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT q.payload FROM question_asks a JOIN questions q ON q.id = a.question_id
                 WHERE a.agent_id = ?1 AND q.status IN ('open', 'escalated')
                 ORDER BY q.created_at ASC, q.id ASC",
                params![asker],
            )
        })
        .await
    }

    async fn list_by_task(&self, task: TaskId) -> AppResult<Vec<Question>> {
        let task = task.to_string();
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM questions
                 WHERE task_id = ?1
                 ORDER BY created_at ASC, id ASC",
                params![task],
            )
        })
        .await
    }

    async fn find_answered_by_fingerprint(
        &self,
        project: ProjectId,
        fingerprint: &str,
        since: OffsetDateTime,
    ) -> AppResult<Option<Question>> {
        let project = project.to_string();
        let fingerprint = fingerprint.to_owned();
        let since = time_to_nanos(since).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            let rows = query_payloads(
                conn,
                "SELECT payload FROM questions
                 WHERE project_id = ?1 AND fingerprint = ?2 AND status = 'answered'
                   AND answered_at IS NOT NULL AND answered_at >= ?3
                 ORDER BY answered_at DESC, id DESC
                 LIMIT 1",
                params![project, fingerprint, since],
            )?;
            Ok(rows.into_iter().next())
        })
        .await
    }

    async fn find_open_by_fingerprint(
        &self,
        project: ProjectId,
        fingerprint: &str,
    ) -> AppResult<Option<Question>> {
        let project = project.to_string();
        let fingerprint = fingerprint.to_owned();
        blocking(&self.db, move |conn| {
            let found = query_payloads(
                conn,
                "SELECT payload FROM questions
                 WHERE project_id = ?1 AND fingerprint = ?2 AND status IN ('open', 'escalated')
                 ORDER BY created_at ASC, id ASC
                 LIMIT 1",
                params![project, fingerprint],
            )?;
            Ok(found.into_iter().next())
        })
        .await
    }

    async fn list_by_group(&self, group: QuestionGroupId) -> AppResult<Vec<Question>> {
        let group = group.to_string();
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT q.payload FROM question_asks a JOIN questions q ON q.id = a.question_id
                 WHERE a.group_id = ?1
                 ORDER BY a.position, q.created_at, q.id",
                params![group],
            )
        })
        .await
    }

    async fn list_undelivered(&self) -> AppResult<Vec<Question>> {
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM questions
                 WHERE status NOT IN ('open', 'escalated')
                   AND id IN (SELECT question_id FROM question_asks WHERE delivered_at IS NULL)
                 ORDER BY created_at, id",
                params![],
            )
        })
        .await
    }
}
