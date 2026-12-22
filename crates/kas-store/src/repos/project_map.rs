//! Column mapping between [`Project`] and the `projects` table.

use crate::codec::{from_json, nanos_to_time};
use crate::error::StoreError;
use kas_domain::{
    ForgeSettings, IconColor, IsolationMode, Project, ProjectDescription, ProjectIcon, ProjectId,
    ProjectName, Repo,
};
use std::path::PathBuf;

/// Column list shared by every project query; order matches [`map_project`].
pub(super) const COLUMNS: &str = "id, name, created_at_nanos, repos_json, root, description,
    icon_kind, icon_value, icon_color, isolation, coordinator_can_edit_identity, storage_path,
    forge_json";

pub(super) fn icon_columns(icon: &ProjectIcon) -> (&'static str, Option<String>, Option<String>) {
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

pub(super) fn isolation_column(mode: IsolationMode) -> &'static str {
    match mode {
        IsolationMode::InPlace => "in_place",
        IsolationMode::Worktrees => "worktrees",
    }
}

pub(super) fn map_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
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
    let forge_json: Option<String> = row.get(12)?;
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
    if let Some(text) = forge_json {
        let forge: ForgeSettings = from_json(&text)
            .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
        project.set_forge(forge);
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
