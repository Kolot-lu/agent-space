//! Effective [`ModelChoice`] cascade (agent → role → project → global).

use kas_domain::{ModelChoice, ModelDefaults};

/// Resolves the effective [`ModelChoice`] for spawn / UI pre-fill.
///
/// Precedence (first present wins): `agent_override` → `role_override` → project default
/// (coordinator or worker field) → `global` default. Never invents a provider.
#[must_use]
pub fn resolve_model(
    for_coordinator: bool,
    agent_override: Option<&ModelChoice>,
    role_override: Option<&ModelChoice>,
    project: Option<&ModelDefaults>,
    global: &ModelDefaults,
) -> ModelChoice {
    if let Some(choice) = agent_override {
        return choice.clone();
    }
    if let Some(choice) = role_override {
        return choice.clone();
    }
    if let Some(defaults) = project {
        return pick(for_coordinator, defaults).clone();
    }
    pick(for_coordinator, global).clone()
}

fn pick(for_coordinator: bool, defaults: &ModelDefaults) -> &ModelChoice {
    if for_coordinator {
        &defaults.coordinator
    } else {
        &defaults.worker
    }
}
