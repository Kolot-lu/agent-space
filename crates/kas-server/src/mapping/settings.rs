//! Model settings and provider catalog mapping.

use kas_app::{
    ModelCatalogSource, ModelCatalogView, ModelOption as AppModelOption,
    ProviderAvailability as AppProviderAvailability, ProviderInfo as AppProviderInfo,
};
use kas_domain::{self as domain, RoleName};
use kas_protocol::{
    ApiError, CommandOutput, ModelDefaults, ModelOption, ModelSettings, ProviderAvailability,
    ProviderInfo, RoleModel,
};

use super::agent::{model_choice, model_choice_in};
use super::error::api_error;
use super::time::unix_millis;
use kas_app::AppError;

/// Maps an application provider info onto the wire DTO.
#[must_use]
pub(crate) fn provider_info(info: &AppProviderInfo) -> ProviderInfo {
    ProviderInfo {
        id: info.id.as_str().to_owned(),
        display_name: info.display_name.clone(),
        supports_mcp: info.supports_mcp,
        availability: provider_availability(info.availability),
        skills_dir: info.skills_dir.clone(),
    }
}

fn provider_availability(availability: AppProviderAvailability) -> ProviderAvailability {
    match availability {
        AppProviderAvailability::Available => ProviderAvailability::Available,
        AppProviderAvailability::Planned => ProviderAvailability::Planned,
    }
}

/// Maps an application model option onto the wire DTO.
#[must_use]
pub(crate) fn model_option(option: &AppModelOption) -> ModelOption {
    let reasoning_efforts = option
        .reasoning_efforts
        .iter()
        .map(domain::ReasoningEffort::as_str)
        .map(ToOwned::to_owned)
        .collect();
    ModelOption {
        id: option.id.as_str().to_owned(),
        display_name: option.display_name.clone(),
        reasoning_efforts,
        context_window: None,
    }
}

/// Maps a catalog view onto [`CommandOutput::Models`].
#[must_use]
pub(crate) fn models_output(view: &ModelCatalogView) -> CommandOutput {
    CommandOutput::Models {
        provider: view.provider.as_str().to_owned(),
        models: view.models.iter().map(model_option).collect(),
        source: match view.source {
            ModelCatalogSource::Discovered => "discovered".to_owned(),
            ModelCatalogSource::Fallback => "fallback".to_owned(),
        },
        discovered_at: view.discovered_at.map(unix_millis),
    }
}

/// Maps domain model defaults onto the wire DTO.
#[must_use]
pub(crate) fn model_defaults(defaults: &domain::ModelDefaults) -> ModelDefaults {
    ModelDefaults {
        coordinator: model_choice(&defaults.coordinator),
        worker: model_choice(&defaults.worker),
    }
}

/// Parses wire model defaults into the domain type.
///
/// # Errors
/// Returns a wire [`ApiError`] when any nested field fails validation.
pub(crate) fn model_defaults_in(
    defaults: &ModelDefaults,
) -> Result<domain::ModelDefaults, ApiError> {
    Ok(domain::ModelDefaults {
        coordinator: model_choice_in(&defaults.coordinator)?,
        worker: model_choice_in(&defaults.worker)?,
    })
}

/// Builds the wire settings snapshot from stored scopes.
#[must_use]
pub(crate) fn model_settings(
    global: &domain::ModelDefaults,
    project: Option<&domain::ModelDefaults>,
    roles: &[(RoleName, domain::ModelChoice)],
    last_used: Option<&domain::ModelChoice>,
) -> ModelSettings {
    ModelSettings {
        global: model_defaults(global),
        project: project.map(model_defaults),
        roles: roles
            .iter()
            .map(|(role, choice)| RoleModel {
                role: role.as_str().to_owned(),
                model: model_choice(choice),
            })
            .collect(),
        last_used: last_used.map(model_choice),
    }
}

/// Parses a role name from the wire.
///
/// # Errors
/// Returns a wire [`ApiError`] when the name is invalid.
pub(crate) fn role_name_in(role: String) -> Result<RoleName, ApiError> {
    RoleName::new(role).map_err(|err| api_error(AppError::Domain(err)))
}
