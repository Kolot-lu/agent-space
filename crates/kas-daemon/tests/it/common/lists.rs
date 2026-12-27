//! `/ui` list-command helpers for `kas-daemon` integration tests.

use super::ui::request_output;
use kas_protocol::{
    Agent, Command, CommandOutput, PermissionRequest, ProjectId, RequestId, ServerMessage, Task,
};
use std::collections::VecDeque;

pub(crate) async fn list_agents(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
) -> Vec<Agent> {
    match request_output(
        ws,
        request_id,
        Command::ListAgents {
            project: project.clone(),
            include_removed: false,
        },
        backlog,
    )
    .await
    {
        CommandOutput::Agents { agents } => agents,
        other => panic!("expected Agents, got {other:?}"),
    }
}

pub(crate) async fn list_tasks(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
) -> Vec<Task> {
    match request_output(
        ws,
        request_id,
        Command::ListTasks {
            project: project.clone(),
        },
        backlog,
    )
    .await
    {
        CommandOutput::Tasks { tasks } => tasks,
        other => panic!("expected Tasks, got {other:?}"),
    }
}

pub(crate) async fn list_pending_permissions(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
) -> Vec<PermissionRequest> {
    match request_output(
        ws,
        request_id,
        Command::ListPendingPermissions {
            project: project.clone(),
        },
        backlog,
    )
    .await
    {
        CommandOutput::Permissions { requests } => requests,
        other => panic!("expected Permissions, got {other:?}"),
    }
}

pub(crate) fn agent_named(agents: &[Agent], name: &str) -> Agent {
    agents
        .iter()
        .find(|agent| agent.name == name)
        .cloned()
        .unwrap_or_else(|| panic!("agent named {name} not listed"))
}
