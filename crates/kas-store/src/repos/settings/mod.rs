//! SQLite [`SettingsRepo`](kas_app::SettingsRepo).

mod backup_keep;
mod build_budget;
mod command_limits;
mod notify;
mod resources;
mod rows;
mod session_policy;

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{
    AppResult, CommandLimits, SessionPolicy, SettingsRepo, StoredResources, StoredSettings,
};
use kas_domain::{ModelChoice, ModelDefaults, ProjectId, ProviderId, RoleName};
use rows::{
    DEFAULTS_CONFLICT_SET, choice_row, defaults_row, map_defaults, map_last_used,
    map_project_defaults, map_provider_binary, map_role_row,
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
            let mut stmt = conn
                .prepare(
                    "SELECT provider, path FROM settings_provider_binary ORDER BY provider ASC",
                )
                .map_err(StoreError::from)?;
            let provider_binaries = collect_rows(
                stmt.query_map([], map_provider_binary)
                    .map_err(StoreError::from)?,
            )?;
            Ok(StoredSettings {
                global,
                projects,
                roles,
                last_used,
                provider_binaries,
            })
        })
        .await
    }

    async fn save_global(&self, defaults: &ModelDefaults) -> AppResult<()> {
        let row = defaults_row(defaults);
        blocking(&self.db, move |conn| {
            let sql = format!(
                "INSERT INTO settings_global (
                    id, coordinator_provider, coordinator_model, coordinator_reasoning_effort,
                    worker_provider, worker_model, worker_reasoning_effort
                 ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET {DEFAULTS_CONFLICT_SET}"
            );
            execute_unit(
                conn,
                &sql,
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
                    let sql = format!(
                        "INSERT INTO settings_project (
                            project_id, coordinator_provider, coordinator_model,
                            coordinator_reasoning_effort, worker_provider, worker_model,
                            worker_reasoning_effort
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                         ON CONFLICT(project_id) DO UPDATE SET {DEFAULTS_CONFLICT_SET}"
                    );
                    execute_unit(
                        conn,
                        &sql,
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

    async fn provider_binary(
        &self,
        provider: &ProviderId,
    ) -> AppResult<Option<std::path::PathBuf>> {
        let provider_id = provider.as_str().to_owned();
        blocking(&self.db, move |conn| {
            let path = conn
                .query_row(
                    "SELECT path FROM settings_provider_binary WHERE provider = ?1",
                    params![provider_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            Ok(path.map(std::path::PathBuf::from))
        })
        .await
    }

    async fn save_provider_binary(
        &self,
        provider: &ProviderId,
        path: &std::path::Path,
    ) -> AppResult<()> {
        let provider_id = provider.as_str().to_owned();
        let path = path.display().to_string();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO settings_provider_binary (provider, path) VALUES (?1, ?2)
                 ON CONFLICT(provider) DO UPDATE SET path = excluded.path",
                params![provider_id, path],
            )
        })
        .await
    }

    async fn clear_provider_binary(&self, provider: &ProviderId) -> AppResult<()> {
        let provider_id = provider.as_str().to_owned();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "DELETE FROM settings_provider_binary WHERE provider = ?1",
                params![provider_id],
            )
        })
        .await
    }

    async fn load_command_limits(&self) -> AppResult<Option<CommandLimits>> {
        command_limits::load(&self.db).await
    }

    async fn save_command_limits(&self, limits: &CommandLimits) -> AppResult<()> {
        command_limits::save(&self.db, limits).await
    }

    async fn load_resources(&self) -> AppResult<StoredResources> {
        resources::load(&self.db).await
    }

    async fn save_resources(&self, stored: &StoredResources) -> AppResult<()> {
        resources::save(&self.db, *stored).await
    }

    async fn load_build_budget(&self) -> AppResult<Option<u64>> {
        build_budget::load(&self.db).await
    }

    async fn save_build_budget(&self, bytes: Option<u64>) -> AppResult<()> {
        build_budget::save(&self.db, bytes).await
    }

    async fn load_backup_keep_daily(&self) -> AppResult<Option<u32>> {
        backup_keep::load(&self.db).await
    }

    async fn save_backup_keep_daily(&self, keep: u32) -> AppResult<()> {
        backup_keep::save(&self.db, keep).await
    }

    async fn load_session_policy(&self) -> AppResult<Option<SessionPolicy>> {
        session_policy::load(&self.db).await
    }

    async fn save_session_policy(&self, policy: &SessionPolicy) -> AppResult<()> {
        session_policy::save(&self.db, *policy).await
    }
}
