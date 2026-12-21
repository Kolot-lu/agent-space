//! Skill settings mapping onto wire DTOs.

use super::view::roles_out;
use super::write::roles_in;
use kas_app::SkillView;
use kas_domain::{SkillInput, SkillName, SkillSource};
use kas_protocol::{ApiError, SkillInputDto, SkillSourceDto, SkillViewDto};

/// Parses a wire skill name.
///
/// # Errors
/// Returns [`ApiError`] when the name fails domain rules.
pub(crate) fn skill_name_in(name: String) -> Result<SkillName, ApiError> {
    SkillName::new(name).map_err(|err| super::view::invalid(&err.to_string()))
}

/// Maps a user skill write onto domain input.
///
/// # Errors
/// Returns [`ApiError`] when the name or roles fail domain rules.
pub(crate) fn skill_input_in(input: SkillInputDto) -> Result<SkillInput, ApiError> {
    SkillInput::new(
        skill_name_in(input.name)?,
        source_in(input.source),
        roles_in(input.roles)?,
    )
    .map_err(|err| super::view::invalid(&err.to_string()))
}

/// Maps a listed skill onto the wire DTO.
#[must_use]
pub(crate) fn skill_view(view: &SkillView) -> SkillViewDto {
    SkillViewDto {
        name: view.name.as_str().to_owned(),
        description: view.description.clone(),
        roles: roles_out(&view.roles),
        enabled: view.enabled,
        source: source_out(&view.source),
        global: view.global,
    }
}

fn source_in(source: SkillSourceDto) -> SkillSource {
    match source {
        SkillSourceDto::Folder { path } => folder_source(path),
        SkillSourceDto::Git { url, rev } => git_source(url, rev),
        SkillSourceDto::Repo { path } => repo_source(path),
    }
}

fn source_out(source: &SkillSource) -> SkillSourceDto {
    match source {
        SkillSource::Folder { path } => folder_dto(path),
        SkillSource::Git { url, rev } => git_dto(url, rev.as_deref()),
        SkillSource::Repo { path } => repo_dto(path),
    }
}

fn folder_source(path: String) -> SkillSource {
    SkillSource::Folder { path }
}

fn git_source(url: String, rev: Option<String>) -> SkillSource {
    SkillSource::Git { url, rev }
}

fn repo_source(path: String) -> SkillSource {
    SkillSource::Repo { path }
}

fn folder_dto(path: &str) -> SkillSourceDto {
    SkillSourceDto::Folder {
        path: path.to_owned(),
    }
}

fn git_dto(url: &str, rev: Option<&str>) -> SkillSourceDto {
    SkillSourceDto::Git {
        url: url.to_owned(),
        rev: rev.map(str::to_owned),
    }
}

fn repo_dto(path: &str) -> SkillSourceDto {
    SkillSourceDto::Repo {
        path: path.to_owned(),
    }
}
