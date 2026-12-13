//! Shared fixture builders for port suites.

use crate::AppError;
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, ModelChoice, ModelId, PermissionMode, ProjectId,
    ProviderId, RoleName, Task, TaskId, TaskSpec, TaskTitle,
};

/// Asserts a `Result` is `Ok` and returns the value.
pub(super) fn unwrap_ok<T, E>(result: Result<T, E>) -> Option<T> {
    assert!(result.is_ok());
    result.ok()
}

/// Builds a worker agent with a fixed model for suites.
pub(super) fn worker_agent(id: AgentId, project: ProjectId, name: &str) -> Option<Agent> {
    let name = unwrap_ok(AgentName::new(name))?;
    let role = unwrap_ok(RoleName::new("core"))?;
    let provider = unwrap_ok(ProviderId::new("claude"))?;
    let model = unwrap_ok(ModelId::new("opus"))?;
    Some(Agent::new(
        id,
        project,
        name,
        role,
        AgentKind::Worker,
        ModelChoice {
            provider,
            model,
            reasoning_effort: None,
        },
        PermissionMode::Manual,
    ))
}

/// Builds a todo task for suites.
pub(super) fn todo_task(id: TaskId, project: ProjectId, title: &str) -> Option<Task> {
    let title = unwrap_ok(TaskTitle::new(title))?;
    let role = unwrap_ok(RoleName::new("core"))?;
    Some(Task::new(id, project, title, TaskSpec::default(), role))
}

/// Asserts delete of a missing id returns [`AppError::NotFound`].
pub(super) fn assert_not_found(result: &Result<(), AppError>, entity: &str) {
    assert!(matches!(
        result,
        Err(AppError::NotFound {
            entity: got,
            ..
        }) if *got == entity
    ));
}
