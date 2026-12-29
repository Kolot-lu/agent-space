//! Model default resolution and write-through settings cache.

mod choice;
mod resolve;

pub use resolve::resolve_model;

use crate::AppResult;
use crate::error::AppError;
use crate::events::{AppEvent, EventBus};
use crate::ports::{
    AgentConnector, ModelCatalogRepo, ProviderAvailability, ProviderInfo, SettingsRepo,
};
use crate::provider_not_supported_yet;
use crate::services::lock;
use crate::services::model_catalog::current_catalog;
use kas_domain::{ModelChoice, ModelDefaults, ProjectId, ProviderId, RoleName};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Cached global / project / role model defaults with SQLite write-through.
///
/// Resolution for spawn uses [`Self::resolve`], which loads scopes and calls [`resolve_model`].
/// [`Self::last_used`] is separate (UI prefill later) and is not part of the cascade.
pub struct SettingsService {
    repo: Arc<dyn SettingsRepo>,
    connector: Arc<dyn AgentConnector>,
    /// Discovered catalogs; without them choices are checked against the connector fallback.
    catalogs: Option<Arc<dyn ModelCatalogRepo>>,
    bus: Arc<dyn EventBus>,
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
        connector: Arc<dyn AgentConnector>,
        bus: Arc<dyn EventBus>,
        fallback_global: ModelDefaults,
    ) -> AppResult<Self> {
        let stored = repo.load().await?;
        Ok(Self {
            repo,
            connector,
            catalogs: None,
            bus,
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

    /// Checks choices against the stored discovered catalogs (the list the user and the
    /// coordinator are shown), falling back to the connector list per provider.
    #[must_use]
    pub fn with_model_catalogs(mut self, catalogs: Arc<dyn ModelCatalogRepo>) -> Self {
        self.catalogs = Some(catalogs);
        self
    }

    /// Returns a clone of the global model defaults.
    #[must_use]
    pub fn global_defaults(&self) -> ModelDefaults {
        lock(&self.inner).global.clone()
    }

    /// Persists then replaces the global model defaults.
    ///
    /// Model aliases are stored as their catalog id; see [`Self::set_role_override`].
    ///
    /// # Errors
    /// Returns validation or storage failures; the in-memory cache is unchanged on failure.
    pub async fn set_global_defaults(&self, defaults: ModelDefaults) -> AppResult<()> {
        let defaults = self.canonical_defaults(&defaults).await?;
        self.repo.save_global(&defaults).await?;
        lock(&self.inner).global = defaults;
        self.publish_changed(None);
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
    /// Returns validation or storage failures; the in-memory cache is unchanged on failure.
    pub async fn set_project_defaults(
        &self,
        project: ProjectId,
        defaults: Option<ModelDefaults>,
    ) -> AppResult<()> {
        let defaults = match defaults {
            Some(value) => Some(self.canonical_defaults(&value).await?),
            None => None,
        };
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
        drop(state);
        self.publish_changed(Some(project));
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
    /// An unambiguous model alias (id without `[...]` options, `auto`) is stored
    /// as its catalog id; an effort on a model without effort options is dropped. Read the
    /// stored value back with [`Self::role_override`].
    ///
    /// # Errors
    /// Returns validation or storage failures; the in-memory cache is unchanged on failure.
    pub async fn set_role_override(
        &self,
        project: ProjectId,
        role: RoleName,
        choice: Option<ModelChoice>,
    ) -> AppResult<()> {
        let choice = match choice {
            Some(value) => Some(self.canonical_choice(&value, false).await?),
            None => None,
        };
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
        drop(state);
        self.publish_changed(Some(project));
        Ok(())
    }

    /// Persists then remembers the last model used for a project (UI prefill).
    ///
    /// Does not validate — records what was actually spawned. Does not publish settings events.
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

    fn publish_changed(&self, project: Option<ProjectId>) {
        self.bus.publish(AppEvent::ModelSettingsChanged { project });
    }

    async fn canonical_defaults(&self, defaults: &ModelDefaults) -> AppResult<ModelDefaults> {
        Ok(ModelDefaults {
            coordinator: self.canonical_choice(&defaults.coordinator, true).await?,
            worker: self.canonical_choice(&defaults.worker, false).await?,
        })
    }

    /// Validates a live model switch and returns the choice with its catalog model id.
    ///
    /// An empty catalog, or a provider the connector does not list, means the provider's models
    /// are not known, so `choice` is accepted as is.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] for an unknown model or unsupported effort, or catalog
    /// lookup failures.
    pub async fn canonical_model(&self, choice: &ModelChoice) -> AppResult<ModelChoice> {
        // A provider this connector does not list has no catalog to check against; whoever
        // starts the session reports it.
        if find_provider(&self.connector.providers(), &choice.provider).is_none() {
            return Ok(choice.clone());
        }
        let catalog = current_catalog(
            self.catalogs.as_deref(),
            self.connector.as_ref(),
            &choice.provider,
        )
        .await?;
        if catalog.models.is_empty() {
            return Ok(choice.clone());
        }
        choice::resolve_choice(&catalog.models, choice).map_err(AppError::Validation)
    }

    /// Validates `choice` and returns it with its catalog model id (see [`choice::resolve_choice`]).
    async fn canonical_choice(
        &self,
        choice: &ModelChoice,
        require_mcp: bool,
    ) -> AppResult<ModelChoice> {
        let providers = self.connector.providers();
        let info = find_provider(&providers, &choice.provider).ok_or_else(|| {
            AppError::Validation(format!("unknown provider `{}`", choice.provider))
        })?;
        if info.availability == ProviderAvailability::Planned {
            return Err(provider_not_supported_yet(&choice.provider));
        }
        if require_mcp && !info.supports_mcp {
            return Err(AppError::Validation(format!(
                "provider `{}` does not support MCP (required for coordinator)",
                choice.provider
            )));
        }
        let catalog = current_catalog(
            self.catalogs.as_deref(),
            self.connector.as_ref(),
            &choice.provider,
        )
        .await?;
        choice::resolve_choice(&catalog.models, choice).map_err(AppError::Validation)
    }
}

fn find_provider<'a>(providers: &'a [ProviderInfo], id: &ProviderId) -> Option<&'a ProviderInfo> {
    providers.iter().find(|info| &info.id == id)
}
