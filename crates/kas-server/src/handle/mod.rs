//! Dispatch authenticated UI commands onto application services.

mod agents;
mod backup;
mod checkpoint;
mod commands;
mod limits;
mod mailbox;
mod panic;
mod projects;
mod provider_setup;
mod review;
mod settings;
mod shutdown;

use crate::ShutdownHandle;
use crate::UiHost;
use crate::doctor::DoctorRunner;
use crate::mapping;
use kas_app::{
    AgentService, AppError, AppResult, CheckpointService, CommandService, CoordinatorService,
    DataService, Deps, LimitService, MailboxService, ModelCatalogService, PanicService,
    ProjectService, ProviderSetupService, ReviewService, SettingsService, TaskService,
};
use kas_domain::{Agent, AgentId, TaskId};
use kas_protocol::{Command, CommandOutput, Outcome};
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
    commands: Arc<CommandService>,
    panic: Arc<PanicService>,
    review: Arc<ReviewService>,
    checkpoints: Arc<CheckpointService>,
    data: Arc<DataService>,
    limits: Arc<LimitService>,
    coordinator: Arc<CoordinatorService>,
    settings: Arc<SettingsService>,
    setup: Arc<ProviderSetupService>,
    model_catalog: Arc<ModelCatalogService>,
    doctor: DoctorRunner,
    shutdown: ShutdownHandle,
}

impl Handler {
    /// Builds project/task services; reuses the process-wide agent, mailbox, commands, coordinator
    /// and settings services.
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
            commands: host.commands,
            panic: host.panic,
            review: host.review,
            checkpoints: host.checkpoints,
            data: host.data,
            limits: host.limits,
            coordinator,
            settings,
            setup: host.setup,
            model_catalog: host.model_catalog,
            doctor: host.doctor,
            shutdown: host.shutdown,
        }
    }

    async fn with_task<F, Fut>(&self, task: kas_protocol::TaskId, f: F) -> Outcome
    where
        F: FnOnce(TaskId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        match mapping::parse_task_id(&task) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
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
            Command::GetTaskReview { task } => self.get_task_review(task).await,
            Command::ApproveTask { task } => self.approve_task(task).await,
            Command::SendBackTask { task, comment } => self.send_back_task(task, comment).await,
            Command::ListCheckpoints { task } => self.list_checkpoints(task).await,
            Command::CreateCheckpoint { task, label } => self.create_checkpoint(task, label).await,
            Command::CheckpointDiff { task, number } => self.checkpoint_diff(task, number).await,
            Command::RollbackCheckpoint { task, number } => {
                self.rollback_checkpoint(task, number).await
            }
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
            Command::Shutdown => self.shutdown().await,
            Command::ListCommands {
                ref project,
                ref agent,
                include_finished,
            } => self.list_commands(project.as_ref(), agent.as_ref(), include_finished),
            Command::GetCommandOutput { ref id, tail } => self.get_command_output(id, tail),
            Command::KillCommand { ref id, reason } => self.kill_command(id, reason).await,
            Command::CancelCommand { ref id } => self.cancel_command(id),
            Command::MoveCommandToFront { ref id } => self.move_command_to_front(id),
            Command::SetCommandLimits { ref limits } => self.set_command_limits(limits).await,
            Command::GetSystemLoad => self.get_system_load(),
            Command::GetPanicPreview => self.get_panic_preview().await,
            Command::Panic => self.panic_all().await,
            Command::ListBackups => self.list_backups().await,
            Command::CreateBackup => self.create_backup().await,
            Command::RestoreBackup { name } => self.restore_backup(name).await,
            Command::SetBackupKeepDaily { keep } => self.set_backup_keep_daily(keep).await,
            Command::ListLimits => self.list_limits().await,
            Command::ResumeAgentNow { agent } => self.resume_agent_now(agent).await,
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
