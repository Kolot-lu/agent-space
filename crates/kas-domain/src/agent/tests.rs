use super::*;
use crate::{AgentId, AgentName, ModelChoice, ModelId, ProjectId, ProviderId, RepoId, RoleName};
use std::path::{Path, PathBuf};
use uuid::Uuid;

fn sample_agent(mode: PermissionMode) -> Agent {
    let model = ModelChoice {
        provider: ProviderId::new("claude").unwrap(),
        model: ModelId::new("opus").unwrap(),
        reasoning_effort: None,
    };
    Agent::new(
        AgentId::from_uuid(Uuid::nil()),
        ProjectId::from_uuid(Uuid::nil()),
        AgentName::new("worker").unwrap(),
        RoleName::new("core").unwrap(),
        AgentKind::Worker,
        model,
        mode,
    )
}

#[test]
fn apply_leaves_status_unchanged_on_error() {
    let mut agent = sample_agent(PermissionMode::Manual);
    assert!(agent.apply(AgentCommand::TurnStarted).is_err());
    assert_eq!(agent.status().name(), "created");
}

#[test]
fn failed_agent_can_start_again() {
    let mut agent = sample_agent(PermissionMode::Manual);
    agent
        .apply(AgentCommand::Fail {
            reason: "transport closed".into(),
        })
        .unwrap();
    agent.apply(AgentCommand::Start).unwrap();
    assert_eq!(agent.status().name(), "starting");
}

#[test]
fn set_permission_mode_updates_mode() {
    let mut agent = sample_agent(PermissionMode::Manual);
    assert_eq!(agent.permission_mode(), PermissionMode::Manual);
    agent.set_permission_mode(PermissionMode::Auto);
    assert_eq!(agent.permission_mode(), PermissionMode::Auto);
    agent.set_permission_mode(PermissionMode::AcceptEdits);
    assert_eq!(agent.permission_mode(), PermissionMode::AcceptEdits);
}

#[test]
fn deserializes_legacy_worktree_path() {
    let mut agent = sample_agent(PermissionMode::Manual);
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd: PathBuf::from("/old"),
        repo: RepoId::from_uuid(Uuid::from_u128(1)),
        others: Vec::new(),
        read_only: Vec::new(),
    });
    let mut value = serde_json::to_value(&agent).unwrap();
    let obj = value.as_object_mut().unwrap();
    obj.remove("workspace");
    obj.insert(
        "worktree_path".into(),
        serde_json::Value::String("/legacy".into()),
    );
    let loaded: Agent = serde_json::from_value(value).unwrap();
    let workspace = loaded.workspace().unwrap();
    assert_eq!(workspace.cwd(), Path::new("/legacy"));
    assert!(matches!(workspace, AgentWorkspace::Worktree { .. }));
}
