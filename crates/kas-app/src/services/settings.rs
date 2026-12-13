//! Model default resolution and write-through settings cache.

use crate::AppResult;
use crate::ports::SettingsRepo;
use kas_domain::{ModelChoice, ModelDefaults, ProjectId, RoleName};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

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

/// Cached global / project / role model defaults with SQLite write-through.
///
/// Resolution for spawn uses [`Self::resolve`], which loads scopes and calls [`resolve_model`].
/// [`Self::last_used`] is separate (UI prefill later) and is not part of the cascade.
pub struct SettingsService {
    repo: Arc<dyn SettingsRepo>,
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
    /// Loads stored settings into the cache; missing global falls back to `fallback_global`.
    ///
    /// # Errors
    /// Returns storage failures from [`SettingsRepo::load`].
    pub async fn load(
        repo: Arc<dyn SettingsRepo>,
        fallback_global: ModelDefaults,
    ) -> AppResult<Self> {
        let stored = repo.load().await?;
        Ok(Self {
            repo,
            inner: Mutex::new(SettingsState {
                global: stored.global.unwrap_or(fallback_global),
                project: stored.projects.into_iter().collect(),
                role: stored
                    .roles
                    .into_iter()
                    .map(|(id, name, choice)| ((id, name), choice))
                    .collect(),
                last_used: stored.last_used.into_iter().collect(),
            }),
        })
    }

    /// Returns a clone of the global model defaults.
    #[must_use]
    pub fn global_defaults(&self) -> ModelDefaults {
        lock(&self.inner).global.clone()
    }

    /// Persists then replaces the global model defaults.
    ///
    /// # Errors
    /// Returns storage failures; the in-memory cache is unchanged on failure.
    pub async fn set_global_defaults(&self, defaults: ModelDefaults) -> AppResult<()> {
        self.repo.save_global(&defaults).await?;
        lock(&self.inner).global = defaults;
        Ok(())
    }

    /// Returns project-level defaults when set.
    #[must_use]
    pub fn project_defaults(&self, project: ProjectId) -> Option<ModelDefaults> {
        lock(&self.inner).project.get(&project).cloned()
    }

    /// Persists then sets or clears project-level coordinator/worker defaults.
    ///
    /// # Errors
    /// Returns storage failures; the in-memory cache is unchanged on failure.
    pub async fn set_project_defaults(
        &self,
        project: ProjectId,
        defaults: Option<ModelDefaults>,
    ) -> AppResult<()> {
        self.repo.save_project(project, defaults.as_ref()).await?;
        let mut state = lock(&self.inner);
        match defaults {
            Some(value) => {
                state.project.insert(project, value);
            }
            None => {
                state.project.remove(&project);
            }
        }
        Ok(())
    }

    /// Returns a role override when set.
    #[must_use]
    pub fn role_override(&self, project: ProjectId, role: &RoleName) -> Option<ModelChoice> {
        lock(&self.inner)
            .role
            .get(&(project, role.clone()))
            .cloned()
    }

    /// Role overrides of one project, sorted by role name (for the settings screen).
    #[must_use]
    pub fn role_overrides(&self, project: ProjectId) -> Vec<(RoleName, ModelChoice)> {
        let state = lock(&self.inner);
        let mut overrides: Vec<(RoleName, ModelChoice)> = state
            .role
            .iter()
            .filter(|((id, _), _)| *id == project)
            .map(|((_, role), choice)| (role.clone(), choice.clone()))
            .collect();
        overrides.sort_by(|left, right| left.0.cmp(&right.0));
        overrides
    }

    /// Persists then sets or clears the model override for a project role.
    ///
    /// # Errors
    /// Returns storage failures; the in-memory cache is unchanged on failure.
    pub async fn set_role_override(
        &self,
        project: ProjectId,
        role: RoleName,
        choice: Option<ModelChoice>,
    ) -> AppResult<()> {
        self.repo.save_role(project, &role, choice.as_ref()).await?;
        let mut state = lock(&self.inner);
        match choice {
            Some(value) => {
                state.role.insert((project, role), value);
            }
            None => {
                state.role.remove(&(project, role));
            }
        }
        Ok(())
    }

    /// Persists then remembers the last model used for a project (UI prefill).
    ///
    /// # Errors
    /// Returns storage failures; the in-memory cache is unchanged on failure.
    pub async fn record_last_used(&self, project: ProjectId, choice: ModelChoice) -> AppResult<()> {
        self.repo.save_last_used(project, &choice).await?;
        lock(&self.inner).last_used.insert(project, choice);
        Ok(())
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
    use kas_domain::{ModelId, ProviderId};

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
