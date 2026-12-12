//! Successful command payloads on the wire.

use crate::dto::{Agent, AgentEvent, DoctorReport, Message, PermissionRequest, Project, Task};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Successful result body inside a response `outcome`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum CommandOutput {
    /// Command completed with no payload.
    Done,
    /// List of projects.
    Projects {
        /// Projects.
        projects: Vec<Project>,
    },
    /// A single project.
    Project {
        /// Project.
        project: Project,
    },
    /// List of agents.
    Agents {
        /// Agents.
        agents: Vec<Agent>,
    },
    /// A single agent.
    Agent {
        /// Agent.
        agent: Agent,
    },
    /// Agent timeline events.
    AgentEvents {
        /// Events in ascending sequence order.
        events: Vec<AgentEvent>,
    },
    /// List of tasks.
    Tasks {
        /// Tasks.
        tasks: Vec<Task>,
    },
    /// List of mailbox messages.
    Messages {
        /// Messages.
        messages: Vec<Message>,
    },
    /// Pending permission requests.
    Permissions {
        /// Permission requests.
        requests: Vec<PermissionRequest>,
    },
    /// Doctor report.
    Doctor {
        /// Report.
        report: DoctorReport,
    },
}
