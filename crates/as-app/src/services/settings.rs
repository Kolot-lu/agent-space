//! Model default resolution (ARCHITECTURE §18).

use as_domain::ModelChoice;

/// Global or per-project defaults for coordinator and worker spawns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDefaults {
    /// Default model when starting the project coordinator.
    pub coordinator: ModelChoice,
    /// Default model when starting a worker without an override.
    pub worker: ModelChoice,
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use as_domain::{ModelId, ProviderId};

    fn choice(provider: &str, model: &str) -> ModelChoice {
        ModelChoice {
            provider: ProviderId::new(provider).expect("provider"),
            model: ModelId::new(model).expect("model"),
            reasoning_effort: None,
        }
    }

    #[test]
    fn agent_override_wins() {
        let global = ModelDefaults {
            coordinator: choice("claude", "opus"),
            worker: choice("claude", "sonnet"),
        };
        let agent = choice("cursor", "composer");
        let got = resolve_model(false, Some(&agent), None, None, &global);
        assert_eq!(got, agent);
    }

    #[test]
    fn falls_through_to_global_worker() {
        let global = ModelDefaults {
            coordinator: choice("claude", "opus"),
            worker: choice("fake", "fake-model"),
        };
        let got = resolve_model(false, None, None, None, &global);
        assert_eq!(got.provider.as_str(), "fake");
    }
}
