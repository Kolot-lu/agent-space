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

#[test]
fn only_an_agent_at_rest_can_be_removed() {
    let at = time::OffsetDateTime::UNIX_EPOCH;
    let fail = || AgentCommand::Fail {
        reason: "boom".into(),
    };
    for commands in [
        vec![],
        vec![AgentCommand::Start, AgentCommand::Suspend],
        vec![AgentCommand::Stop],
        vec![fail()],
    ] {
        let mut agent = sample_agent(PermissionMode::Manual);
        for command in commands {
            agent.apply(command).unwrap();
        }
        agent.remove(at).unwrap();
        assert_eq!(agent.removed_at(), Some(at));
    }

    let mut agent = sample_agent(PermissionMode::Manual);
    for command in [
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
    ] {
        agent.apply(command).unwrap();
        assert!(
            agent.clone().remove(at).is_err(),
            "{}",
            agent.status().name()
        );
    }
}

#[test]
fn removed_agent_takes_no_command_and_stays_removed_after_a_round_trip() {
    let mut agent = sample_agent(PermissionMode::Manual);
    agent.remove(time::OffsetDateTime::UNIX_EPOCH).unwrap();
    assert!(agent.apply(AgentCommand::Start).is_err());
    assert!(agent.remove(time::OffsetDateTime::UNIX_EPOCH).is_err());
    let json = serde_json::to_string(&agent).unwrap();
    let back: Agent = serde_json::from_str(&json).unwrap();
    assert_eq!(back, agent);
    assert!(back.is_removed());
}

#[test]
fn coordinator_cannot_be_removed() {
    let worker = sample_agent(PermissionMode::Manual);
    let mut coordinator = Agent::new(
        worker.id(),
        worker.project_id(),
        worker.name().clone(),
        worker.role().clone(),
        AgentKind::Coordinator,
        worker.model().clone(),
        PermissionMode::Manual,
    );
    assert!(
        coordinator
            .remove(time::OffsetDateTime::UNIX_EPOCH)
            .is_err()
    );
    assert!(!coordinator.is_removed());
}
