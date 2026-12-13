//! Client commands and spawn payload on the wire.

use crate::dto::{AgentKind, ModelChoice, ModelDefaults, PermissionMode};
use crate::ids::{AgentId, PermissionRequestId, ProjectId, TaskId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Request body inside a client `request` frame.
///
/// Each variant documents the [`CommandOutput`](crate::CommandOutput) variant returned on success.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Lists all projects. Returns [`CommandOutput::Projects`](crate::CommandOutput::Projects).
    ListProjects,
    /// Creates a project. Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    CreateProject {
        /// Display name.
        name: String,
        /// Filesystem path for the project root.
        path: String,
    },
    /// Deletes a project. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    DeleteProject {
        /// Project to delete.
        project: ProjectId,
    },
    /// Lists agents in a project. Returns [`CommandOutput::Agents`](crate::CommandOutput::Agents).
    ListAgents {
        /// Project whose agents to list.
        project: ProjectId,
    },
    /// Spawns an agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    SpawnAgent {
        /// Project that owns the agent.
        project: ProjectId,
        /// Spawn parameters.
        agent: NewAgent,
    },
    /// Sends text input to an agent. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SendInput {
        /// Target agent.
        agent: AgentId,
        /// Input text.
        text: String,
    },
    /// Pauses an agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    PauseAgent {
        /// Agent to pause.
        agent: AgentId,
    },
    /// Resumes a paused agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    ResumeAgent {
        /// Agent to resume.
        agent: AgentId,
    },
    /// Stops an agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    StopAgent {
        /// Agent to stop.
        agent: AgentId,
    },
    /// Tails agent events with `seq > after_seq`, ascending.
    /// Returns [`CommandOutput::AgentEvents`](crate::CommandOutput::AgentEvents).
    TailEvents {
        /// Agent whose timeline to read.
        agent: AgentId,
        /// Return events with sequence greater than this value.
        after_seq: u64,
        /// Maximum number of events to return.
        limit: u32,
    },
    /// Changes an agent's permission mode. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    SetPermissionMode {
        /// Agent whose mode to change.
        agent: AgentId,
        /// New permission handling mode.
        mode: PermissionMode,
    },
    /// Sends text to the project coordinator.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SendToCoordinator {
        /// Project whose coordinator receives the text.
        project: ProjectId,
        /// Message text.
        text: String,
        /// Mode for the coordinator if this message starts it; ignored when it already exists
        /// (use `SetPermissionMode` for that). Defaults to `manual`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        permission_mode: Option<PermissionMode>,
    },
    /// Lists tasks in a project. Returns [`CommandOutput::Tasks`](crate::CommandOutput::Tasks).
    ListTasks {
        /// Project whose tasks to list.
        project: ProjectId,
    },
    /// Lists messages newest first. Returns [`CommandOutput::Messages`](crate::CommandOutput::Messages).
    ListMessages {
        /// Project whose mailbox to read.
        project: ProjectId,
        /// Maximum number of messages.
        limit: u32,
    },
    /// Lists pending permission requests.
    /// Returns [`CommandOutput::Permissions`](crate::CommandOutput::Permissions).
    ListPendingPermissions {
        /// Project whose pending permissions to list.
        project: ProjectId,
    },
    /// Answers a permission request. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    AnswerPermission {
        /// Permission request to answer.
        request: PermissionRequestId,
        /// Chosen option id.
        option_id: String,
    },
    /// Runs doctor checks. Returns [`CommandOutput::Doctor`](crate::CommandOutput::Doctor).
    Doctor,
    /// Lists registered providers. Returns [`CommandOutput::Providers`](crate::CommandOutput::Providers).
    ListProviders,
    /// Lists models for a provider. Returns [`CommandOutput::Models`](crate::CommandOutput::Models).
    ListModels {
        /// Provider id whose catalog to return.
        provider: String,
    },
    /// Reads model settings. Returns [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings).
    GetModelSettings {
        /// When set, includes project defaults, roles and last used for that project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        project: Option<ProjectId>,
    },
    /// Sets global model defaults. Returns [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings)
    /// (global view, `project: None`).
    SetGlobalModels {
        /// New global coordinator/worker defaults.
        defaults: ModelDefaults,
    },
    /// Sets or clears project model defaults. Returns
    /// [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings) for that project.
    SetProjectModels {
        /// Project whose defaults to change.
        project: ProjectId,
        /// New defaults, or `None` to clear.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        defaults: Option<ModelDefaults>,
    },
    /// Sets or clears a role model override. Returns
    /// [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings) for that project.
    SetRoleModel {
        /// Project that owns the role.
        project: ProjectId,
        /// Role name.
        role: String,
        /// New override, or `None` to clear.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        model: Option<ModelChoice>,
    },
    /// Resolves the effective model for a spawn. Returns [`CommandOutput::Model`](crate::CommandOutput::Model).
    ResolveModel {
        /// Project scope for resolution.
        project: ProjectId,
        /// Role used in the cascade.
        role: String,
        /// Coordinator vs worker picks which project/global field applies.
        kind: AgentKind,
    },
}

/// Parameters for spawning a new agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NewAgent {
    /// Agent name.
    pub name: String,
    /// Role name.
    pub role: String,
    /// Coordinator or worker.
    pub kind: AgentKind,
    /// Model selection.
    pub model: ModelChoice,
    /// Permission handling mode.
    pub permission_mode: PermissionMode,
    /// Optional task to assign on spawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
}
