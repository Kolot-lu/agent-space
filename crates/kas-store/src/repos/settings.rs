//! SQLite [`SettingsRepo`](kas_app::SettingsRepo).

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppResult, SettingsRepo, StoredSettings};
use kas_domain::{
    ModelChoice, ModelDefaults, ModelId, ProjectId, ProviderId, ReasoningEffort, RoleName,
};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed settings repository.
#[derive(Clone)]
pub struct SqliteSettingsRepo {
    db: Db,
}

impl SqliteSettingsRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl SettingsRepo for SqliteSettingsRepo {
    async fn load(&self) -> AppResult<StoredSettings> {
        blocking(&self.db, move |conn| {
            let global = conn
                .query_row(
                    "SELECT coordinator_provider, coordinator_model, coordinator_reasoning_effort,
                            worker_provider, worker_model, worker_reasoning_effort
                     FROM settings_global WHERE id = 1",
                    [],
                    map_defaults,
                )
                .optional()
                .map_err(StoreError::from)?;
            let mut stmt = conn
                .prepare(
                    "SELECT project_id, coordinator_provider, coordinator_model,
                            coordinator_reasoning_effort, worker_provider, worker_model,
                            worker_reasoning_effort
                     FROM settings_project ORDER BY project_id ASC",
                )
                .map_err(StoreError::from)?;
            let projects = collect_rows(
                stmt.query_map([], map_project_defaults)
                    .map_err(StoreError::from)?,
            )?;
            let mut stmt = conn
                .prepare(
                    "SELECT project_id, role, provider, model, reasoning_effort
                     FROM settings_role ORDER BY project_id ASC, role ASC",
                )
                .map_err(StoreError::from)?;
            let roles = collect_rows(stmt.query_map([], map_role_row).map_err(StoreError::from)?)?;
            let mut stmt = conn
                .prepare(
                    "SELECT project_id, provider, model, reasoning_effort
                     FROM settings_last_used ORDER BY project_id ASC",
                )
                .map_err(StoreError::from)?;
            let last_used = collect_rows(
                stmt.query_map([], map_last_used)
                    .map_err(StoreError::from)?,
            )?;
            Ok(StoredSettings {
                global,
                projects,
                roles,
                last_used,
            })
        })
        .await
    }

    async fn save_global(&self, defaults: &ModelDefaults) -> AppResult<()> {
        let row = defaults_row(defaults);
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO settings_global (
                    id, coordinator_provider, coordinator_model, coordinator_reasoning_effort,
                    worker_provider, worker_model, worker_reasoning_effort
                 ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                    coordinator_provider = excluded.coordinator_provider,
                    coordinator_model = excluded.coordinator_model,
                    coordinator_reasoning_effort = excluded.coordinator_reasoning_effort,
                    worker_provider = excluded.worker_provider,
                    worker_model = excluded.worker_model,
                    worker_reasoning_effort = excluded.worker_reasoning_effort",
                params![row.0, row.1, row.2, row.3, row.4, row.5],
            )
        })
        .await
    }

    async fn save_project(
        &self,
        project: ProjectId,
        defaults: Option<&ModelDefaults>,
    ) -> AppResult<()> {
        let project_id = project.to_string();
        match defaults {
            None => {
                blocking(&self.db, move |conn| {
                    execute_unit(
                        conn,
                        "DELETE FROM settings_project WHERE project_id = ?1",
                        params![project_id],
                    )
                })
                .await
            }
            Some(defaults) => {
                let row = defaults_row(defaults);
                blocking(&self.db, move |conn| {
                    execute_unit(
                        conn,
                        "INSERT INTO settings_project (
                            project_id, coordinator_provider, coordinator_model,
                            coordinator_reasoning_effort, worker_provider, worker_model,
                            worker_reasoning_effort
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                         ON CONFLICT(project_id) DO UPDATE SET
                            coordinator_provider = excluded.coordinator_provider,
                            coordinator_model = excluded.coordinator_model,
                            coordinator_reasoning_effort = excluded.coordinator_reasoning_effort,
                            worker_provider = excluded.worker_provider,
                            worker_model = excluded.worker_model,
                            worker_reasoning_effort = excluded.worker_reasoning_effort",
                        params![project_id, row.0, row.1, row.2, row.3, row.4, row.5],
                    )
                })
                .await
            }
        }
    }

    async fn save_role(
        &self,
        project: ProjectId,
        role: &RoleName,
        choice: Option<&ModelChoice>,
    ) -> AppResult<()> {
        let project_id = project.to_string();
        let role_name = role.as_str().to_owned();
        match choice {
            None => {
                blocking(&self.db, move |conn| {
                    execute_unit(
                        conn,
                        "DELETE FROM settings_role WHERE project_id = ?1 AND role = ?2",
                        params![project_id, role_name],
                    )
                })
                .await
            }
            Some(choice) => {
                let row = choice_row(choice);
                blocking(&self.db, move |conn| {
                    execute_unit(
                        conn,
                        "INSERT INTO settings_role (
                            project_id, role, provider, model, reasoning_effort
                         ) VALUES (?1, ?2, ?3, ?4, ?5)
                         ON CONFLICT(project_id, role) DO UPDATE SET
                            provider = excluded.provider,
                            model = excluded.model,
                            reasoning_effort = excluded.reasoning_effort",
                        params![project_id, role_name, row.0, row.1, row.2],
                    )
                })
                .await
            }
        }
    }

    async fn save_last_used(&self, project: ProjectId, choice: &ModelChoice) -> AppResult<()> {
        let project_id = project.to_string();
        let row = choice_row(choice);
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO settings_last_used (project_id, provider, model, reasoning_effort)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(project_id) DO UPDATE SET
                    provider = excluded.provider,
                    model = excluded.model,
                    reasoning_effort = excluded.reasoning_effort",
                params![project_id, row.0, row.1, row.2],
            )
        })
        .await
    }
}

type DefaultsRow = (
    String,
    String,
    Option<String>,
    String,
    String,
    Option<String>,
);
type ChoiceRow = (String, String, Option<String>);

fn defaults_row(defaults: &ModelDefaults) -> DefaultsRow {
    let coordinator = choice_row(&defaults.coordinator);
    let worker = choice_row(&defaults.worker);
    (
        coordinator.0,
        coordinator.1,
        coordinator.2,
        worker.0,
        worker.1,
        worker.2,
    )
}

fn choice_row(choice: &ModelChoice) -> ChoiceRow {
    (
        choice.provider.as_str().to_owned(),
        choice.model.as_str().to_owned(),
        choice
            .reasoning_effort
            .as_ref()
            .map(|effort| effort.as_str().to_owned()),
    )
}

fn map_defaults(row: &rusqlite::Row<'_>) -> rusqlite::Result<ModelDefaults> {
    Ok(ModelDefaults {
        coordinator: map_choice_cols(row, 0, 1, 2)?,
        worker: map_choice_cols(row, 3, 4, 5)?,
    })
}

fn map_project_defaults(row: &rusqlite::Row<'_>) -> rusqlite::Result<(ProjectId, ModelDefaults)> {
    let project = parse_project_id(&row.get::<_, String>(0)?)?;
    let defaults = ModelDefaults {
        coordinator: map_choice_cols(row, 1, 2, 3)?,
        worker: map_choice_cols(row, 4, 5, 6)?,
    };
    Ok((project, defaults))
}

fn map_role_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(ProjectId, RoleName, ModelChoice)> {
    let project = parse_project_id(&row.get::<_, String>(0)?)?;
    let role = RoleName::new(row.get::<_, String>(1)?)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let choice = map_choice_cols(row, 2, 3, 4)?;
    Ok((project, role, choice))
}

fn map_last_used(row: &rusqlite::Row<'_>) -> rusqlite::Result<(ProjectId, ModelChoice)> {
    let project = parse_project_id(&row.get::<_, String>(0)?)?;
    let choice = map_choice_cols(row, 1, 2, 3)?;
    Ok((project, choice))
}

fn map_choice_cols(
    row: &rusqlite::Row<'_>,
    provider_idx: usize,
    model_idx: usize,
    effort_idx: usize,
) -> rusqlite::Result<ModelChoice> {
    let provider = ProviderId::new(row.get::<_, String>(provider_idx)?)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let model = ModelId::new(row.get::<_, String>(model_idx)?)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let reasoning_effort = match row.get::<_, Option<String>>(effort_idx)? {
        None => None,
        Some(value) => Some(
            ReasoningEffort::new(value)
                .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?,
        ),
    };
    Ok(ModelChoice {
        provider,
        model,
        reasoning_effort,
    })
}

fn parse_project_id(text: &str) -> rusqlite::Result<ProjectId> {
    text.parse::<ProjectId>()
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))
}
