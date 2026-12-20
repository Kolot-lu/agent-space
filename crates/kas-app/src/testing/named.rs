//! Named agents and started tasks shared by kas-app integration tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use crate::{Deps, ProjectScope, TaskService};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, PermissionMode, ProjectId, RoleName, Task, TaskCommand,
    TaskSpec, TaskTitle,
};

/// Saves a coordinator or worker named `name` with the core role and sample model.
pub async fn save_named_agent(
    deps: &Deps,
    project: ProjectId,
    name: &str,
    kind: AgentKind,
) -> AgentId {
    let id = AgentId::from_uuid(deps.ids.next_uuid());
    let agent = Agent::new(
        id,
        project,
        AgentName::new(name).expect("name"),
        RoleName::new("core").expect("role"),
        kind,
        super::sample_model(),
        PermissionMode::Manual,
    );
    deps.agents.save(&agent).await.expect("agent");
    id
}

/// Creates a task with `title` in `project`.
pub async fn create_titled_task(tasks: &TaskService, project: ProjectId, title: &str) -> Task {
    tasks
        .create(
            project,
            TaskTitle::new(title).expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task")
}

/// Assigns `agent` and starts `task`.
pub async fn assign_and_start(tasks: &TaskService, task: Task, agent: AgentId) -> Task {
    let task = tasks
        .assign(ProjectScope::Owner, task.id(), Some(agent))
        .await
        .expect("assign");
    tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start")
}
