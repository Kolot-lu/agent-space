//! Provider and model catalog formatting.

use kas_app::{ModelCatalogView, ModelOption, ProviderHealth, ProviderInfo};
use kas_domain::{ModelChoice, ModelDefaults};

/// One-line provider summary for `list_providers`.
#[must_use]
pub(crate) fn format_provider(info: &ProviderInfo, health: &ProviderHealth) -> String {
    let signed_in = match health.logged_in {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    let version = health.version.as_deref().unwrap_or("-");
    format!(
        "{} installed={} signed_in={signed_in} version={version}",
        info.id, health.installed
    )
}

/// One-line model catalog entry.
#[must_use]
pub(crate) fn format_model_option(model: &ModelOption) -> String {
    let efforts = if model.reasoning_efforts.is_empty() {
        String::new()
    } else {
        let list = model
            .reasoning_efforts
            .iter()
            .map(kas_domain::ReasoningEffort::as_str)
            .collect::<Vec<_>>()
            .join(",");
        format!(" efforts=[{list}]")
    };
    format!("{}{efforts}", model.id)
}

/// Formats a provider catalog view.
#[must_use]
pub(crate) fn format_model_catalog(view: &ModelCatalogView) -> String {
    let models = view
        .models
        .iter()
        .map(format_model_option)
        .collect::<Vec<_>>()
        .join("; ");
    format!("provider={} models=[{models}]", view.provider)
}

/// Formats project model settings (defaults, roles, resolved).
#[must_use]
pub(crate) fn format_model_settings(
    global: &ModelDefaults,
    project: Option<&ModelDefaults>,
    roles: &[(kas_domain::RoleName, ModelChoice)],
    resolved: &[(kas_domain::RoleName, ModelChoice)],
) -> String {
    let mut lines = vec![
        format!("global {}", format_model_defaults(global)),
        match project {
            Some(defaults) => format!("project {}", format_model_defaults(defaults)),
            None => "project (none — using global)".into(),
        },
    ];
    if roles.is_empty() {
        lines.push("roles (none)".into());
    } else {
        for (role, choice) in roles {
            lines.push(format!("role {} {}", role, format_model_choice(choice)));
        }
    }
    for (role, choice) in resolved {
        lines.push(format!("resolved {} {}", role, format_model_choice(choice)));
    }
    lines.join("\n")
}

/// Formats a model choice.
#[must_use]
pub(crate) fn format_model_choice(choice: &ModelChoice) -> String {
    match &choice.reasoning_effort {
        Some(effort) => format!(
            "provider={} model={} effort={}",
            choice.provider, choice.model, effort
        ),
        None => format!("provider={} model={}", choice.provider, choice.model),
    }
}

fn format_model_defaults(defaults: &ModelDefaults) -> String {
    format!(
        "coordinator=({}) worker=({})",
        format_model_choice(&defaults.coordinator),
        format_model_choice(&defaults.worker)
    )
}
