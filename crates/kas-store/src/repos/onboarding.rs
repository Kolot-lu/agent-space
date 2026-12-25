//! SQLite [`OnboardingRepo`](kas_app::ports::OnboardingRepo).

use crate::codec::{nanos_to_time, time_to_nanos, to_json};
use crate::db::Db;
use crate::repos::{blocking, decode_optional_payload, execute_unit};
use kas_app::ports::{OnboardingRepo, OnboardingRun};
use kas_app::{AppError, AppResult};
use kas_domain::{ChangesetId, ProjectId, RepoFindings, RepoId};
use rusqlite::{OptionalExtension, params};
use time::OffsetDateTime;

/// SQLite-backed onboarding findings store.
#[derive(Clone)]
pub struct SqliteOnboardingRepo {
    db: Db,
}

impl SqliteOnboardingRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl OnboardingRepo for SqliteOnboardingRepo {
    async fn save(
        &self,
        changeset: ChangesetId,
        project: ProjectId,
        at: OffsetDateTime,
        findings: &[(RepoId, RepoFindings)],
    ) -> AppResult<()> {
        let id = changeset.to_string();
        let project = project.to_string();
        let created_at = time_to_nanos(at).map_err(AppError::from)?;
        let payload = to_json(&findings).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO onboarding_findings (changeset_id, project_id, created_at, payload)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(changeset_id) DO UPDATE SET
                    project_id = excluded.project_id,
                    created_at = excluded.created_at,
                    payload = excluded.payload",
                params![id, project, created_at, payload],
            )
        })
        .await
    }

    async fn get(&self, changeset: ChangesetId) -> AppResult<Option<Vec<(RepoId, RepoFindings)>>> {
        let key = changeset.to_string();
        blocking(&self.db, move |conn| {
            let payload = conn
                .query_row(
                    "SELECT payload FROM onboarding_findings WHERE changeset_id = ?1",
                    params![key],
                    |row| row.get(0),
                )
                .optional()
                .map_err(crate::error::StoreError::from)
                .map_err(AppError::from)?;
            decode_optional_payload(payload)
        })
        .await
    }

    async fn latest(&self, project: ProjectId) -> AppResult<Option<OnboardingRun>> {
        let key = project.to_string();
        blocking(&self.db, move |conn| {
            let row: Option<(String, i64)> = conn
                .query_row(
                    "SELECT changeset_id, created_at FROM onboarding_findings
                     WHERE project_id = ?1
                     ORDER BY created_at DESC, changeset_id DESC LIMIT 1",
                    params![key],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(crate::error::StoreError::from)
                .map_err(AppError::from)?;
            let Some((id, nanos)) = row else {
                return Ok(None);
            };
            let changeset = id.parse::<ChangesetId>().map_err(AppError::from)?;
            let at = nanos_to_time(nanos).map_err(AppError::from)?;
            Ok(Some(OnboardingRun { changeset, at }))
        })
        .await
    }
}
