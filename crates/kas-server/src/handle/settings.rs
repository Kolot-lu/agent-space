//! Model settings and provider catalog command handlers.

use super::{Handler, failure};
use crate::mapping;
use kas_app::AppResult;
use kas_domain::{ProviderId, RoleName};
use kas_protocol::{
    AgentKind, ApiError, CommandOutput, ModelChoice, ModelDefaults, Outcome, ProjectId,
};
use std::future::Future;

impl Handler {
    pub(super) fn list_providers(&self) -> Outcome {
        let providers = self
            .deps
            .connector
            .providers()
            .iter()
            .map(mapping::provider_info)
            .collect();
        Outcome::Success {
            output: CommandOutput::Providers { providers },
        }
    }

    pub(super) async fn list_models(&self, provider: String) -> Outcome {
        self.models_command(provider, false).await
    }

    pub(super) async fn refresh_models(&self, provider: String) -> Outcome {
        self.models_command(provider, true).await
    }

    async fn models_command(&self, provider: String, refresh: bool) -> Outcome {
        let provider_id = match ProviderId::new(provider) {
            Ok(id) => id,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        let result = if refresh {
            self.model_catalog.refresh(&provider_id).await
        } else {
            self.model_catalog.catalog(&provider_id).await
        };
        match result {
            Ok(view) => Outcome::Success {
                output: mapping::models_output(&view),
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn get_model_settings(&self, project: Option<ProjectId>) -> Outcome {
        match project {
            None => settings_outcome(self, None),
            Some(project) => {
                self.with_project_id(
                    project,
                    |id| async move { settings_outcome(self, Some(id)) },
                )
                .await
            }
        }
    }

    pub(super) async fn set_global_models(&self, defaults: ModelDefaults) -> Outcome {
        let domain = match mapping::model_defaults_in(&defaults) {
            Ok(value) => value,
            Err(error) => return Outcome::Failure { error },
        };
        match self.settings.set_global_defaults(domain).await {
            Ok(()) => settings_outcome(self, None),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn set_project_models(
        &self,
        project: ProjectId,
        defaults: Option<ModelDefaults>,
    ) -> Outcome {
        let domain = match map_optional(defaults.as_ref(), mapping::model_defaults_in) {
            Ok(value) => value,
            Err(error) => return Outcome::Failure { error },
        };
        self.after_project_write(project, |id| self.settings.set_project_defaults(id, domain))
            .await
    }

    pub(super) async fn set_role_model(
        &self,
        project: ProjectId,
        role: String,
        model: Option<ModelChoice>,
    ) -> Outcome {
        let role = match parse_role(role) {
            Ok(name) => name,
            Err(error) => return Outcome::Failure { error },
        };
        let domain = match map_optional(model.as_ref(), mapping::model_choice_in) {
            Ok(value) => value,
            Err(error) => return Outcome::Failure { error },
        };
        self.after_project_write(project, |id| {
            self.settings.set_role_override(id, role, domain)
        })
        .await
    }

    pub(super) async fn resolve_model(
        &self,
        project: ProjectId,
        role: String,
        kind: AgentKind,
    ) -> Outcome {
        let role = match parse_role(role) {
            Ok(name) => name,
            Err(error) => return Outcome::Failure { error },
        };
        let for_coordinator = matches!(kind, AgentKind::Coordinator);
        self.with_project_id(project, |id| async move {
            let model = self.settings.resolve(for_coordinator, id, &role, None);
            Outcome::Success {
                output: CommandOutput::Model {
                    model: mapping::model_choice(&model),
                },
            }
        })
        .await
    }

    async fn after_project_write<F, Fut>(&self, project: ProjectId, write: F) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId) -> Fut,
        Fut: Future<Output = AppResult<()>>,
    {
        self.with_project_id(project, |id| async move {
            match write(id).await {
                Ok(()) => settings_outcome(self, Some(id)),
                Err(err) => failure(err),
            }
        })
        .await
    }
}

fn parse_role(role: String) -> Result<RoleName, ApiError> {
    mapping::role_name_in(role)
}

fn map_optional<T, U, F>(value: Option<&T>, map: F) -> Result<Option<U>, ApiError>
where
    F: FnOnce(&T) -> Result<U, ApiError>,
{
    value.map(map).transpose()
}

fn settings_outcome(handler: &Handler, project: Option<kas_domain::ProjectId>) -> Outcome {
    let global = handler.settings.global_defaults();
    let (project_defaults, roles, last_used) = match project {
        Some(id) => (
            handler.settings.project_defaults(id),
            handler.settings.role_overrides(id),
            handler.settings.last_used(id),
        ),
        None => (None, Vec::new(), None),
    };
    Outcome::Success {
        output: CommandOutput::ModelSettings {
            settings: mapping::model_settings(
                &global,
                project_defaults.as_ref(),
                &roles,
                last_used.as_ref(),
            ),
        },
    }
}
