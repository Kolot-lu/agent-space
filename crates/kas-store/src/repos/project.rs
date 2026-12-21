//! SQLite [`ProjectRepo`](kas_app::ProjectRepo).

use crate::codec::{from_json, nanos_to_time, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppError, AppResult, ProjectRepo};
use kas_domain::{
    IconColor, IsolationMode, Project, ProjectDescription, ProjectIcon, ProjectId, ProjectName,
    Repo,
};
use rusqlite::{OptionalExtension, params};
use std::path::PathBuf;

/// SQLite-backed project repository.
#[derive(Clone)]
pub struct SqliteProjectRepo {
    db: Db,
}

impl SqliteProjectRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl ProjectRepo for SqliteProjectRepo {
    async fn get(&self, id: ProjectId) -> AppResult<Option<Project>> {
        blocking(&self.db, move |conn| {
            conn.query_row(
                "SELECT id, name, created_at_nanos, repos_json, root, description,
                        icon_kind, icon_value, icon_color, isolation,
                        coordinator_can_edit_identity, storage_path
                 FROM projects WHERE id = ?1",
                params![id.to_string()],
                map_project,
            )
            .optional()
            .map_err(StoreError::from)
            .map_err(AppError::from)
        })
        .await
    }

    async fn list(&self) -> AppResult<Vec<Project>> {
        blocking(&self.db, move |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, name, created_at_nanos, repos_json, root, description,
                            icon_kind, icon_value, icon_color, isolation,
                            coordinator_can_edit_identity, storage_path
                     FROM projects
                     ORDER BY created_at_nanos ASC, id ASC",
                )
                .map_err(StoreError::from)?;
            let rows = stmt.query_map([], map_project).map_err(StoreError::from)?;
            collect_rows(rows)
        })
        .await
    }

    async fn save(&self, project: &Project) -> AppResult<()> {
        let id = project.id().to_string();
        let name = project.name().as_str().to_owned();
        let created = time_to_nanos(project.created_at())?;
        let repos_json = to_json(&project.repos()).map_err(AppError::from)?;
        let root = project.root().to_string_lossy().into_owned();
        let description = project.description().map(|d| d.as_str().to_owned());
        let (icon_kind, icon_value, icon_color) = icon_columns(project.icon());
        let isolation = isolation_column(project.isolation());
        let coordinator_can_edit = i64::from(project.coordinator_can_edit_identity());
        let storage_path = project
            .storage_path()
            .map(|path| path.to_string_lossy().into_owned());
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO projects (
                    id, name, created_at_nanos, repos_json, root, description,
                    icon_kind, icon_value, icon_color, isolation,
                    coordinator_can_edit_identity, storage_path
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   created_at_nanos = excluded.created_at_nanos,
                   repos_json = excluded.repos_json,
                   root = excluded.root,
                   description = excluded.description,
                   icon_kind = excluded.icon_kind,
                   icon_value = excluded.icon_value,
                   icon_color = excluded.icon_color,
                   isolation = excluded.isolation,
                   coordinator_can_edit_identity = excluded.coordinator_can_edit_identity,
                   storage_path = excluded.storage_path",
                params![
                    id,
                    name,
                    created,
                    repos_json,
                    root,
                    description,
                    icon_kind,
                    icon_value,
                    icon_color,
                    isolation,
                    coordinator_can_edit,
                    storage_path
                ],
            )
        })
        .await
    }

    async fn delete(&self, id: ProjectId) -> AppResult<()> {
        blocking(&self.db, move |conn| {
            let changed = conn
                .execute(
                    "DELETE FROM projects WHERE id = ?1",
                    params![id.to_string()],
                )
                .map_err(StoreError::from)?;
            if changed == 0 {
                return Err(AppError::NotFound {
                    entity: "project",
                    id: id.to_string(),
                });
            }
            Ok(())
        })
        .await
    }

    async fn delete_data(&self, id: ProjectId) -> AppResult<()> {
        const STATEMENTS: &[&str] = &[
            "DELETE FROM agent_events WHERE agent_id IN (
                SELECT id FROM agents WHERE project_id = ?1
             )",
            "DELETE FROM permission_requests WHERE agent_id IN (
                SELECT id FROM agents WHERE project_id = ?1
             )",
            "DELETE FROM agents WHERE project_id = ?1",
            "DELETE FROM tasks WHERE project_id = ?1",
            "DELETE FROM messages WHERE project_id = ?1",
            "DELETE FROM memory_records WHERE project_id = ?1",
            "DELETE FROM code_files WHERE project_id = ?1",
            "DELETE FROM module_summaries WHERE project_id = ?1",
            "DELETE FROM search_chunks WHERE project_id = ?1",
            "DELETE FROM storage_marks WHERE project_id = ?1",
            "DELETE FROM reports WHERE project_id = ?1",
            "DELETE FROM feed_entries WHERE project_id = ?1",
            "DELETE FROM project_autonomy WHERE project_id = ?1",
            "DELETE FROM secret_uses WHERE project_id = ?1",
            "DELETE FROM secrets WHERE project_id = ?1",
            "DELETE FROM changesets WHERE project_id = ?1",
            "DELETE FROM onboarding_findings WHERE project_id = ?1",
            "DELETE FROM questions WHERE project_id = ?1",
            "DELETE FROM usage_entries WHERE project_id = ?1",
            "DELETE FROM token_budgets WHERE project_id = ?1",
            "DELETE FROM task_reviews WHERE project_id = ?1",
            "DELETE FROM projects WHERE id = ?1",
        ];
        let project_id = id.to_string();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            let exists: bool = tx
                .query_row(
                    "SELECT 1 FROM projects WHERE id = ?1",
                    params![project_id.as_str()],
                    |_| Ok(true),
                )
                .optional()
                .map_err(StoreError::from)?
                .unwrap_or(false);
            if !exists {
                return Err(AppError::NotFound {
                    entity: "project",
                    id: project_id,
                });
            }
            crate::repos::memory::purge_project_vectors(&tx, project_id.as_str())?;
            for sql in STATEMENTS {
                tx.execute(sql, params![project_id.as_str()])
                    .map_err(StoreError::from)?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }
}

fn icon_columns(icon: &ProjectIcon) -> (&'static str, Option<String>, Option<String>) {
    match icon {
        ProjectIcon::Monogram => ("monogram", None, None),
        ProjectIcon::Emoji { emoji, color } => (
            "emoji",
            Some(emoji.clone()),
            Some(color_column(*color).into()),
        ),
        ProjectIcon::Image { file } => ("image", Some(file.clone()), None),
    }
}

fn color_column(color: IconColor) -> &'static str {
    color.as_str()
}

fn isolation_column(mode: IsolationMode) -> &'static str {
    match mode {
        IsolationMode::InPlace => "in_place",
        IsolationMode::Worktrees => "worktrees",
    }
}

fn map_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    let id_text: String = row.get(0)?;
    let name_text: String = row.get(1)?;
    let nanos: i64 = row.get(2)?;
    let repos_json: String = row.get(3)?;
    let root_text: String = row.get(4)?;
    let description_text: Option<String> = row.get(5)?;
    let icon_kind: String = row.get(6)?;
    let icon_value: Option<String> = row.get(7)?;
    let icon_color: Option<String> = row.get(8)?;
    let isolation_text: String = row.get(9)?;
    let coordinator_flag: i64 = row.get(10)?;
    let storage_path: Option<String> = row.get(11)?;
    let id = id_text
        .parse::<ProjectId>()
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let name = ProjectName::new(name_text)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let created_at = nanos_to_time(nanos)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let repos: Vec<Repo> = from_json(&repos_json)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let mut project = Project::new(id, name, created_at);
    if !root_text.is_empty() {
        project
            .set_root(PathBuf::from(root_text))
            .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    }
    if let Some(text) = description_text {
        let description = ProjectDescription::new(text)
            .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
        project.set_description(Some(description));
    }
    let icon = parse_icon(&icon_kind, icon_value.as_deref(), icon_color.as_deref())
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    project.set_icon(icon);
    let isolation = parse_isolation(&isolation_text)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    project.set_isolation(isolation);
    project.set_coordinator_can_edit_identity(coordinator_flag != 0);
    if let Some(path) = storage_path.filter(|text| !text.is_empty()) {
        project
            .set_storage_path(Some(PathBuf::from(path)))
            .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    }
    project
        .set_repos(repos)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    Ok(project)
}

fn parse_icon(
    kind: &str,
    value: Option<&str>,
    color: Option<&str>,
) -> Result<ProjectIcon, StoreError> {
    match kind {
        "monogram" => Ok(ProjectIcon::Monogram),
        "emoji" => {
            let emoji =
                value.ok_or_else(|| StoreError::Internal("emoji icon missing value".into()))?;
            let color = parse_color(color.unwrap_or("gray"))?;
            ProjectIcon::emoji(emoji, color).map_err(|err| StoreError::Internal(err.to_string()))
        }
        "image" => {
            let file = value
                .ok_or_else(|| StoreError::Internal("image icon missing value".into()))?
                .to_owned();
            Ok(ProjectIcon::Image { file })
        }
        other => Err(StoreError::Internal(format!("unknown icon_kind `{other}`"))),
    }
}

fn parse_color(value: &str) -> Result<IconColor, StoreError> {
    IconColor::parse(value).map_err(|err| StoreError::Internal(err.to_string()))
}

fn parse_isolation(value: &str) -> Result<IsolationMode, StoreError> {
    match value {
        "in_place" => Ok(IsolationMode::InPlace),
        "worktrees" => Ok(IsolationMode::Worktrees),
        other => Err(StoreError::Internal(format!("unknown isolation `{other}`"))),
    }
}
