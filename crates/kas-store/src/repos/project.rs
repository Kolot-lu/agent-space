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
                        icon_kind, icon_value, icon_color, isolation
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
                            icon_kind, icon_value, icon_color, isolation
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
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO projects (
                    id, name, created_at_nanos, repos_json, root, description,
                    icon_kind, icon_value, icon_color, isolation
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   created_at_nanos = excluded.created_at_nanos,
                   repos_json = excluded.repos_json,
                   root = excluded.root,
                   description = excluded.description,
                   icon_kind = excluded.icon_kind,
                   icon_value = excluded.icon_value,
                   icon_color = excluded.icon_color,
                   isolation = excluded.isolation",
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
                    isolation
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
    match color {
        IconColor::Gray => "gray",
        IconColor::Red => "red",
        IconColor::Orange => "orange",
        IconColor::Amber => "amber",
        IconColor::Green => "green",
        IconColor::Teal => "teal",
        IconColor::Blue => "blue",
        IconColor::Indigo => "indigo",
        IconColor::Purple => "purple",
        IconColor::Pink => "pink",
    }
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
    match value {
        "gray" => Ok(IconColor::Gray),
        "red" => Ok(IconColor::Red),
        "orange" => Ok(IconColor::Orange),
        "amber" => Ok(IconColor::Amber),
        "green" => Ok(IconColor::Green),
        "teal" => Ok(IconColor::Teal),
        "blue" => Ok(IconColor::Blue),
        "indigo" => Ok(IconColor::Indigo),
        "purple" => Ok(IconColor::Purple),
        "pink" => Ok(IconColor::Pink),
        other => Err(StoreError::Internal(format!(
            "unknown icon_color `{other}`"
        ))),
    }
}

fn parse_isolation(value: &str) -> Result<IsolationMode, StoreError> {
    match value {
        "in_place" => Ok(IsolationMode::InPlace),
        "worktrees" => Ok(IsolationMode::Worktrees),
        other => Err(StoreError::Internal(format!("unknown isolation `{other}`"))),
    }
}
