//! Dispatch authenticated UI commands onto application services.

mod agents;
mod projects;
mod provider_setup;
mod settings;

use crate::UiHost;
use crate::doctor::DoctorRunner;
use crate::mapping;
use kas_app::{
    AgentService, AppError, AppResult, CoordinatorService, Deps, MailboxService,
    ModelCatalogService, ProjectService, ProviderSetupService, SettingsService, TaskService,
};
use kas_domain::{Agent, AgentId};
use kas_protocol::{Command, CommandOutput, Outcome, PermissionMode};
use std::future::Future;
use std::sync::Arc;

/// Cap for [`Command::TailEvents`] / [`Command::ListMessages`] `limit` fields.
const MAX_LIST_LIMIT: usize = 500;

/// Shared handles used while serving one WebSocket connection.
pub(crate) struct Handler {
    deps: Deps,
    projects: ProjectService,
    tasks: TaskService,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    coordinator: Arc<CoordinatorService>,
    settings: Arc<SettingsService>,
    setup: Arc<ProviderSetupService>,
    model_catalog: Arc<ModelCatalogService>,
    doctor: DoctorRunner,
}

impl Handler {
    /// Builds project/task services; reuses the process-wide agent, mailbox, coordinator and
    /// settings services.
    pub(crate) fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        coordinator: Arc<CoordinatorService>,
        settings: Arc<SettingsService>,
        host: UiHost,
    ) -> Self {
        Self {
            projects: ProjectService::new(deps.clone()),
            tasks: TaskService::new(deps.clone()),
            deps,
            agents,
            mailbox,
            coordinator,
            settings,
            setup: host.setup,
            model_catalog: host.model_catalog,
            doctor: host.doctor,
        }
    }

    /// Runs one command and returns a success or failure outcome.
    #[allow(clippy::too_many_lines)]
    pub(crate) async fn handle(&self, command: Command) -> Outcome {
        match command {
            Command::ListProjects => self.list_projects().await,
            Command::CreateProject {
                name,
                path,
                description,
                icon,
            } => self.create_project(name, path, description, icon).await,
            Command::InspectFolder { path } => self.inspect_folder(path).await,
            Command::RescanProject { id } => self.rescan_project(id).await,
            Command::SetProjectIsolation { id, isolation } => {
                self.set_project_isolation(id, isolation).await
            }
            Command::CreateFirstCommit { id, repo } => self.create_first_commit(id, repo).await,
            Command::UpdateProject {
                id,
                name,
                description,
                icon,
            } => self.update_project(id, name, description, icon).await,
            Command::SetProjectIconImage { id, path } => {
                self.set_project_icon_image(id, path).await
            }
            Command::GetProjectIcon { id } => self.get_project_icon(id).await,
            Command::UndoProjectIdentity { id } => self.undo_project_identity(id).await,
            Command::SetProjectCoordinatorEdits { id, enabled } => {
                self.set_project_coordinator_edits(id, enabled).await
            }
            Command::DeleteProject { project } => self.delete_project(project).await,
            Command::ListTasks { project } => self.list_tasks(project).await,
            Command::ListAgents { project } => self.list_agents(project).await,
            Command::SpawnAgent { project, agent } => self.spawn_agent(project, agent).await,
            Command::SendInput { agent, text } => self.send_input(agent, text).await,
            Command::PauseAgent { agent } => self.pause_agent(agent).await,
            Command::ResumeAgent { agent } => self.resume_agent(agent).await,
            Command::StopAgent { agent } => self.stop_agent(agent).await,
            Command::AnswerPermission { request, option_id } => {
                self.answer_permission(request, option_id).await
            }
            Command::SetPermissionMode { agent, mode } => {
                self.set_permission_mode(agent, mode).await
            }
            Command::TailEvents {
                agent,
                after_seq,
                limit,
            } => self.tail_events(agent, after_seq, limit).await,
            Command::SendToCoordinator {
                project,
                text,
                permission_mode,
            } => {
                self.send_to_coordinator(project, text, permission_mode)
                    .await
            }
            Command::ListMessages { project, limit } => self.list_messages(project, limit).await,
            Command::ListPendingPermissions { project } => {
                self.list_pending_permissions(project).await
            }
            Command::Doctor => self.doctor().await,
            Command::ListProviders => self.list_providers(),
            Command::ListModels { provider } => self.list_models(provider).await,
            Command::RefreshModels { provider } => self.refresh_models(provider).await,
            Command::GetModelSettings { project } => self.get_model_settings(project).await,
            Command::SetGlobalModels { defaults } => self.set_global_models(defaults).await,
            Command::SetProjectModels { project, defaults } => {
                self.set_project_models(project, defaults).await
            }
            Command::SetRoleModel {
                project,
                role,
                model,
            } => self.set_role_model(project, role, model).await,
            Command::ResolveModel {
                project,
                role,
                kind,
            } => self.resolve_model(project, role, kind).await,
            Command::ProviderStatuses => self.provider_statuses().await,
            Command::ProviderStatus { provider } => self.provider_status(provider).await,
            Command::ProviderUseBinary { provider, path } => {
                self.provider_use_binary(provider, path).await
            }
            Command::ProviderSetApiKey { provider, key } => {
                self.provider_set_api_key(provider, key.as_str()).await
            }
            Command::ProviderClearApiKey { provider } => {
                self.provider_clear_api_key(provider).await
            }
            Command::ProviderInstall { provider } => self.provider_install(provider).await,
            Command::ProviderCancelInstall { provider } => {
                self.provider_cancel_install(provider).await
            }
            Command::ProviderUpdate { provider } => self.provider_update(provider).await,
            Command::ProviderRemove { provider } => self.provider_remove(provider).await,
            Command::ProviderSignIn { provider } => self.provider_sign_in(provider).await,
            Command::ProviderSignInReopen { provider } => {
                self.provider_sign_in_reopen(provider).await
            }
            Command::ProviderSignInCancel { provider } => {
                self.provider_sign_in_cancel(provider).await
            }
            Command::ProviderSignOut { provider } => self.provider_sign_out(provider).await,
            Command::ProviderSignOutEverywhere { provider } => {
                self.provider_sign_out_everywhere(provider).await
            }
        }
    }

    async fn list_tasks(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.tasks.list(id).await {
                Ok(tasks) => Outcome::Success {
                    output: CommandOutput::Tasks {
                        tasks: tasks.iter().map(mapping::task).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn send_to_coordinator(
        &self,
        project: kas_protocol::ProjectId,
        text: String,
        permission_mode: Option<PermissionMode>,
    ) -> Outcome {
        let mode = permission_mode.map(mapping::permission_mode_in);
        self.with_project_id(project, |id| async move {
            match self.coordinator.send(id, text, mode).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn list_messages(&self, project: kas_protocol::ProjectId, limit: u32) -> Outcome {
        let capped = capped_limit(limit);
        self.with_project_id(project, |id| async move {
            match self.mailbox.list_by_project(id, capped).await {
                Ok(messages) => {
                    // Repo returns oldest-first among the newest N; protocol wants newest first.
                    let mut wire: Vec<_> = messages.iter().map(mapping::message).collect();
                    wire.reverse();
                    Outcome::Success {
                        output: CommandOutput::Messages { messages: wire },
                    }
                }
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn doctor(&self) -> Outcome {
        let report = (self.doctor)().await;
        Outcome::Success {
            output: CommandOutput::Doctor {
                report: mapping::doctor_report(&report),
            },
        }
    }

    /// Parses `project`, ensures it exists, then runs `f`.
    pub(super) async fn with_project_id<F, Fut>(
        &self,
        project: kas_protocol::ProjectId,
        f: F,
    ) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId) -> Fut,
        Fut: Future<Output = Outcome>,
    {
        let id = match mapping::parse_project_id(&project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self.projects.get(id).await {
            Ok(_) => f(id).await,
            Err(err) => failure(err),
        }
    }

    async fn with_agent_id<F, Fut>(&self, agent: kas_protocol::AgentId, f: F) -> Outcome
    where
        F: FnOnce(AgentId) -> Fut,
        Fut: Future<Output = Outcome>,
    {
        match mapping::parse_agent_id(&agent) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
        }
    }

    async fn agent_mutation<F, Fut>(&self, agent: kas_protocol::AgentId, f: F) -> Outcome
    where
        F: FnOnce(AgentId) -> Fut,
        Fut: Future<Output = AppResult<Agent>>,
    {
        self.with_agent_id(agent, |id| async move { map_agent(f(id).await) })
            .await
    }
}

pub(super) fn capped_limit(limit: u32) -> usize {
    usize::try_from(limit)
        .unwrap_or(MAX_LIST_LIMIT)
        .min(MAX_LIST_LIMIT)
}

fn map_agent(result: AppResult<Agent>) -> Outcome {
    match result {
        Ok(agent) => agent_ok(&agent),
        Err(err) => failure(err),
    }
}

pub(super) fn map_project(result: AppResult<kas_domain::Project>) -> Outcome {
    match result {
        Ok(project) => project_saved(&project),
        Err(err) => failure(err),
    }
}

pub(super) fn domain_failure(err: kas_domain::DomainError) -> Outcome {
    Outcome::Failure {
        error: mapping::api_error(AppError::Domain(err)),
    }
}

pub(super) fn agent_ok(agent: &Agent) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Agent {
            agent: mapping::agent(agent),
        },
    }
}

pub(super) fn done() -> Outcome {
    Outcome::Success {
        output: CommandOutput::Done,
    }
}

pub(super) fn project_saved(project: &kas_domain::Project) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Project {
            project: mapping::project(project),
        },
    }
}

pub(super) fn failure(err: AppError) -> Outcome {
    Outcome::Failure {
        error: mapping::api_error(err),
    }
}
