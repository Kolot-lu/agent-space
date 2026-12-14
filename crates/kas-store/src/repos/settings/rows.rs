//! Row mapping for the settings tables.

use kas_domain::{
    ModelChoice, ModelDefaults, ModelId, ProjectId, ProviderId, ReasoningEffort, RoleName,
};

pub(super) const DEFAULTS_CONFLICT_SET: &str =
    "coordinator_provider = excluded.coordinator_provider,
                    coordinator_model = excluded.coordinator_model,
                    coordinator_reasoning_effort = excluded.coordinator_reasoning_effort,
                    worker_provider = excluded.worker_provider,
                    worker_model = excluded.worker_model,
                    worker_reasoning_effort = excluded.worker_reasoning_effort";

pub(super) type DefaultsRow = (
    String,
    String,
    Option<String>,
    String,
    String,
    Option<String>,
);
pub(super) type ChoiceRow = (String, String, Option<String>);

pub(super) fn defaults_row(defaults: &ModelDefaults) -> DefaultsRow {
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

pub(super) fn choice_row(choice: &ModelChoice) -> ChoiceRow {
    (
        choice.provider.as_str().to_owned(),
        choice.model.as_str().to_owned(),
        choice
            .reasoning_effort
            .as_ref()
            .map(|effort| effort.as_str().to_owned()),
    )
}

pub(super) fn map_defaults(row: &rusqlite::Row<'_>) -> rusqlite::Result<ModelDefaults> {
    Ok(ModelDefaults {
        coordinator: map_choice_cols(row, 0, 1, 2)?,
        worker: map_choice_cols(row, 3, 4, 5)?,
    })
}

pub(super) fn map_project_defaults(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(ProjectId, ModelDefaults)> {
    let project = parse_project_id(&row.get::<_, String>(0)?)?;
    let defaults = ModelDefaults {
        coordinator: map_choice_cols(row, 1, 2, 3)?,
        worker: map_choice_cols(row, 4, 5, 6)?,
    };
    Ok((project, defaults))
}

pub(super) fn map_role_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(ProjectId, RoleName, ModelChoice)> {
    let project = parse_project_id(&row.get::<_, String>(0)?)?;
    let role = RoleName::new(row.get::<_, String>(1)?)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let choice = map_choice_cols(row, 2, 3, 4)?;
    Ok((project, role, choice))
}

pub(super) fn map_provider_binary(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(ProviderId, std::path::PathBuf)> {
    let provider = ProviderId::new(row.get::<_, String>(0)?)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let path = std::path::PathBuf::from(row.get::<_, String>(1)?);
    Ok((provider, path))
}

pub(super) fn map_last_used(row: &rusqlite::Row<'_>) -> rusqlite::Result<(ProjectId, ModelChoice)> {
    let project = parse_project_id(&row.get::<_, String>(0)?)?;
    let choice = map_choice_cols(row, 1, 2, 3)?;
    Ok((project, choice))
}

pub(super) fn map_choice_cols(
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

pub(super) fn parse_project_id(text: &str) -> rusqlite::Result<ProjectId> {
    text.parse::<ProjectId>()
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))
}
