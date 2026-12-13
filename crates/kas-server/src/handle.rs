//! Dispatch authenticated UI commands onto application services.

use crate::doctor::DoctorRunner;
use crate::mapping;
use kas_app::{
    AgentService, AppError, AppResult, CoordinatorService, Deps, MailboxService, ProjectService,
    TaskService,
};
use kas_domain::{Agent, AgentId, Answerer, ProjectName};
use kas_protocol::{Command, CommandOutput, NewAgent, Outcome, PermissionMode};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

/// Cap for [`Command::TailEvents`] / [`Command::ListMessages`] `limit` fields.
const MAX_LIST_LIMIT: usize = 500;

/// Shared handles used while serving one WebSocket connection.
pub(crate) struct Handler {
    projects: ProjectService,
    tasks: TaskService,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    coordinator: Arc<CoordinatorService>,
    doctor: DoctorRunner,
}

impl Handler {
    /// Builds project/task services; reuses the process-wide [`AgentService`],
    /// [`MailboxService`] and [`CoordinatorService`].
    pub(crate) fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        coordinator: Arc<CoordinatorService>,
        doctor: DoctorRunner,
    ) -> Self {
        Self {
            projects: ProjectService::new(deps.clone()),
            tasks: TaskService::new(deps),
            agents,
            mailbox,
            coordinator,
            doctor,
        }
    }

    /// Runs one command and returns a success or failure outcome.
    pub(crate) async fn handle(&self, command: Command) -> Outcome {
        match command {
            Command::ListProjects => self.list_projects().await,
            Command::CreateProject { name, path } => self.create_project(name, path).await,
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
        }
    }

    async fn list_projects(&self) -> Outcome {
        match self.projects.list().await {
            Ok(projects) => Outcome::Success {
                output: CommandOutput::Projects {
                    projects: projects.iter().map(mapping::project).collect(),
                },
            },
            Err(err) => failure(err),
        }
    }

    async fn create_project(&self, name: String, path: String) -> Outcome {
        let name = match ProjectName::new(name) {
            Ok(name) => name,
            Err(err) => {
                return Outcome::Failure {
                    error: mapping::api_error(AppError::Domain(err)),
                };
            }
        };
        match self.projects.create(name, PathBuf::from(path)).await {
            Ok(project) => Outcome::Success {
                output: CommandOutput::Project {
                    project: mapping::project(&project),
                },
            },
            Err(err) => failure(err),
        }
    }

    async fn delete_project(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.projects.delete(id).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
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

    async fn list_agents(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.agents.list(id).await {
                Ok(agents) => Outcome::Success {
                    output: CommandOutput::Agents {
                        agents: agents.iter().map(mapping::agent).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn spawn_agent(&self, project: kas_protocol::ProjectId, agent: NewAgent) -> Outcome {
        let project_id = match mapping::parse_project_id(&project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let fields = match mapping::spawn_fields(&agent) {
            Ok(fields) => fields,
            Err(error) => return Outcome::Failure { error },
        };
        map_agent(
            self.agents
                .spawn(
                    project_id,
                    fields.name,
                    fields.role,
                    fields.kind,
                    fields.model,
                    fields.permission_mode,
                )
                .await,
        )
    }

    async fn send_input(&self, agent: kas_protocol::AgentId, text: String) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            match self.agents.send_input(id, text).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn pause_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.pause(id)).await
    }

    async fn resume_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.resume(id))
            .await
    }

    async fn stop_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.stop(id)).await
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

    async fn set_permission_mode(
        &self,
        agent: kas_protocol::AgentId,
        mode: PermissionMode,
    ) -> Outcome {
        let domain_mode = mapping::permission_mode_in(mode);
        self.agent_mutation(agent, |id| self.agents.set_permission_mode(id, domain_mode))
            .await
    }

    async fn answer_permission(
        &self,
        request: kas_protocol::PermissionRequestId,
        option_id: String,
    ) -> Outcome {
        let id = match mapping::parse_permission_request_id(&request) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self
            .agents
            .answer_permission(id, option_id, Answerer::User)
            .await
        {
            Ok(_) => done(),
            Err(err) => failure(err),
        }
    }

    async fn tail_events(
        &self,
        agent: kas_protocol::AgentId,
        after_seq: u64,
        limit: u32,
    ) -> Outcome {
        let capped = capped_limit(limit);
        self.with_agent_id(agent, |id| async move {
            match self.agents.tail_events(id, after_seq, capped).await {
                Ok(events) => Outcome::Success {
                    output: CommandOutput::AgentEvents {
                        events: events.iter().map(mapping::agent_event).collect(),
                    },
                },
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

    async fn list_pending_permissions(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.agents.list_pending_permissions(id).await {
                Ok(requests) => Outcome::Success {
                    output: CommandOutput::Permissions {
                        requests: requests.iter().map(mapping::permission_request).collect(),
                    },
                },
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

    async fn with_project_id<F, Fut>(&self, project: kas_protocol::ProjectId, f: F) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId) -> Fut,
        Fut: Future<Output = Outcome>,
    {
        match mapping::parse_project_id(&project) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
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

fn capped_limit(limit: u32) -> usize {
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

fn agent_ok(agent: &Agent) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Agent {
            agent: mapping::agent(agent),
        },
    }
}

fn done() -> Outcome {
    Outcome::Success {
        output: CommandOutput::Done,
    }
}

fn failure(err: AppError) -> Outcome {
    Outcome::Failure {
        error: mapping::api_error(err),
    }
}
