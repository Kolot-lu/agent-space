//! Model default resolution and in-memory settings (ARCHITECTURE §18).

use as_domain::{ModelChoice, ProjectId, RoleName};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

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

/// In-memory global / project / role model defaults and per-project last-used choice.
///
/// Resolution for spawn uses [`Self::resolve`], which loads scopes and calls [`resolve_model`].
/// [`Self::last_used`] is separate (UI prefill later) and is not part of the cascade.
pub struct SettingsService {
    inner: Mutex<SettingsState>,
}

#[derive(Debug)]
struct SettingsState {
    global: ModelDefaults,
    project: HashMap<ProjectId, ModelDefaults>,
    role: HashMap<(ProjectId, RoleName), ModelChoice>,
    last_used: HashMap<ProjectId, ModelChoice>,
}

impl SettingsService {
    /// Creates a service with the given global coordinator/worker defaults.
    #[must_use]
    pub fn new(global: ModelDefaults) -> Self {
        Self {
            inner: Mutex::new(SettingsState {
                global,
                project: HashMap::new(),
                role: HashMap::new(),
                last_used: HashMap::new(),
            }),
        }
    }

    /// Returns a clone of the global model defaults.
    #[must_use]
    pub fn global_defaults(&self) -> ModelDefaults {
        lock(&self.inner).global.clone()
    }

    /// Replaces the global model defaults.
    pub fn set_global_defaults(&self, defaults: ModelDefaults) {
        lock(&self.inner).global = defaults;
    }

    /// Returns project-level defaults when set.
    #[must_use]
    pub fn project_defaults(&self, project: ProjectId) -> Option<ModelDefaults> {
        lock(&self.inner).project.get(&project).cloned()
    }

    /// Sets or replaces project-level coordinator/worker defaults.
    pub fn set_project_defaults(&self, project: ProjectId, defaults: ModelDefaults) {
        lock(&self.inner).project.insert(project, defaults);
    }

    /// Returns a role override when set.
    #[must_use]
    pub fn role_override(&self, project: ProjectId, role: &RoleName) -> Option<ModelChoice> {
        lock(&self.inner)
            .role
            .get(&(project, role.clone()))
            .cloned()
    }

    /// Sets or replaces the model override for a project role.
    pub fn set_role_override(&self, project: ProjectId, role: RoleName, choice: ModelChoice) {
        lock(&self.inner).role.insert((project, role), choice);
    }

    /// Remembers the last model used for a project (UI prefill; not part of resolve cascade).
    pub fn record_last_used(&self, project: ProjectId, choice: ModelChoice) {
        lock(&self.inner).last_used.insert(project, choice);
    }

    /// Returns the last model recorded for a project, if any.
    #[must_use]
    pub fn last_used(&self, project: ProjectId) -> Option<ModelChoice> {
        lock(&self.inner).last_used.get(&project).cloned()
    }

    /// Resolves the effective model for spawn using stored scopes and [`resolve_model`].
    ///
    /// `last_used` is intentionally not consulted — only agent / role / project / global.
    #[must_use]
    pub fn resolve(
        &self,
        for_coordinator: bool,
        project: ProjectId,
        role: &RoleName,
        agent_override: Option<&ModelChoice>,
    ) -> ModelChoice {
        let state = lock(&self.inner);
        let role_override = state.role.get(&(project, role.clone()));
        let project_defaults = state.project.get(&project);
        resolve_model(
            for_coordinator,
            agent_override,
            role_override,
            project_defaults,
            &state.global,
        )
    }
}

fn lock(mutex: &Mutex<SettingsState>) -> MutexGuard<'_, SettingsState> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use as_domain::{ModelId, ProviderId};
    use uuid::Uuid;

    fn choice(provider: &str, model: &str) -> ModelChoice {
        ModelChoice {
            provider: ProviderId::new(provider).expect("provider"),
            model: ModelId::new(model).expect("model"),
            reasoning_effort: None,
        }
    }

    fn sample_global() -> ModelDefaults {
        ModelDefaults {
            coordinator: choice("claude", "opus"),
            worker: choice("claude", "sonnet"),
        }
    }

    fn project_id(n: u128) -> ProjectId {
        ProjectId::from_uuid(Uuid::from_u128(n))
    }

    fn role(name: &str) -> RoleName {
        RoleName::new(name).expect("role")
    }

    #[test]
    fn agent_override_wins() {
        let global = sample_global();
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

    #[test]
    fn service_cascade_agent_over_role_project_global() {
        let service = SettingsService::new(sample_global());
        let project = project_id(1);
        let frontend = role("frontend");
        service.set_project_defaults(
            project,
            ModelDefaults {
                coordinator: choice("claude", "project-coord"),
                worker: choice("claude", "project-worker"),
            },
        );
        service.set_role_override(project, frontend.clone(), choice("cursor", "role-model"));
        let agent = choice("fake", "agent-model");
        let got = service.resolve(false, project, &frontend, Some(&agent));
        assert_eq!(got, agent);
    }

    #[test]
    fn service_cascade_role_over_project_and_global() {
        let service = SettingsService::new(sample_global());
        let project = project_id(2);
        let frontend = role("frontend");
        service.set_project_defaults(
            project,
            ModelDefaults {
                coordinator: choice("claude", "project-coord"),
                worker: choice("claude", "project-worker"),
            },
        );
        service.set_role_override(project, frontend.clone(), choice("cursor", "role-model"));
        let got = service.resolve(false, project, &frontend, None);
        assert_eq!(got, choice("cursor", "role-model"));
    }

    #[test]
    fn service_cascade_project_worker_over_global() {
        let service = SettingsService::new(sample_global());
        let project = project_id(3);
        service.set_project_defaults(
            project,
            ModelDefaults {
                coordinator: choice("claude", "project-coord"),
                worker: choice("cursor", "project-worker"),
            },
        );
        let got = service.resolve(false, project, &role("core"), None);
        assert_eq!(got, choice("cursor", "project-worker"));
    }

    #[test]
    fn service_cascade_uses_coordinator_field() {
        let service = SettingsService::new(sample_global());
        let project = project_id(4);
        service.set_project_defaults(
            project,
            ModelDefaults {
                coordinator: choice("claude", "project-coord"),
                worker: choice("claude", "project-worker"),
            },
        );
        let got = service.resolve(true, project, &role("lead"), None);
        assert_eq!(got, choice("claude", "project-coord"));
    }

    #[test]
    fn service_falls_through_to_global_when_no_project() {
        let service = SettingsService::new(sample_global());
        let got = service.resolve(true, project_id(99), &role("lead"), None);
        assert_eq!(got, choice("claude", "opus"));
    }

    #[test]
    fn last_used_recorded_but_not_in_resolve() {
        let service = SettingsService::new(sample_global());
        let project = project_id(5);
        let last = choice("fake", "last-used");
        service.record_last_used(project, last.clone());
        assert_eq!(service.last_used(project), Some(last));
        let got = service.resolve(false, project, &role("core"), None);
        assert_eq!(got, choice("claude", "sonnet"));
    }

    #[test]
    fn get_set_global_and_project_defaults() {
        let service = SettingsService::new(sample_global());
        let updated = ModelDefaults {
            coordinator: choice("fake", "g-coord"),
            worker: choice("fake", "g-worker"),
        };
        service.set_global_defaults(updated.clone());
        assert_eq!(service.global_defaults(), updated);
        let project = project_id(6);
        let project_defaults = ModelDefaults {
            coordinator: choice("cursor", "p-coord"),
            worker: choice("cursor", "p-worker"),
        };
        service.set_project_defaults(project, project_defaults.clone());
        assert_eq!(service.project_defaults(project), Some(project_defaults));
        assert_eq!(service.role_override(project, &role("missing")), None);
    }
}
