//! Every `/ui` [`Command`] maps to a coordinator MCP tool or an explicit UI-only reason.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{INIT_BODY, LIST_BODY, fixture, post_ok, router_for, tool_names};
use kas_mcp::ToolsetKind;
use kas_protocol::{
    AgentId as WireAgentId, AgentKind as WireAgentKind, Command, CommandId, CommandLimits,
    IsolationMode, ModelChoice, ModelDefaults as WireDefaults, NewAgent,
    PermissionMode as WirePermissionMode, PermissionRequestId, ProjectIconInput,
    ProjectId as WireProjectId, RepoId, TaskId,
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parity {
    Tool(&'static str),
    UiOnly(&'static str),
}

/// Exhaustive classification: a new [`Command`] variant fails to compile until listed.
fn classify(command: &Command) -> Parity {
    match command {
        Command::UpdateProject { .. } => Parity::Tool("update_project"),
        Command::UndoProjectIdentity { .. } => Parity::Tool("undo_project_identity"),
        Command::RescanProject { .. } => Parity::Tool("rescan_project"),
        Command::SetProjectIsolation { .. } => Parity::Tool("set_project_isolation"),
        Command::ListAgents { .. } => Parity::Tool("list_agents"),
        Command::SpawnAgent { .. } => Parity::Tool("spawn_agent"),
        Command::SendInput { .. } => Parity::Tool("send_input"),
        Command::PauseAgent { .. } => Parity::Tool("pause_agent"),
        Command::ResumeAgent { .. } => Parity::Tool("resume_agent"),
        Command::ResumeAgentNow { .. } => Parity::Tool("resume_agent_now"),
        Command::StopAgent { .. } => Parity::Tool("stop_agent"),
        Command::TailEvents { .. } => Parity::Tool("get_agent_output"),
        Command::SetPermissionMode { .. } => Parity::Tool("set_permission_mode"),
        Command::ListTasks { .. } => Parity::Tool("list_tasks"),
        Command::GetTaskReview { .. } => Parity::Tool("get_task_review"),
        Command::ApproveTask { .. } | Command::SendBackTask { .. } => Parity::Tool("update_task"),
        Command::ListCheckpoints { .. } => Parity::Tool("list_checkpoints"),
        Command::CreateCheckpoint { .. } => Parity::Tool("create_checkpoint"),
        Command::CheckpointDiff { .. } => Parity::Tool("get_checkpoint_diff"),
        Command::RollbackCheckpoint { .. } => Parity::Tool("rollback_task"),
        Command::ListMessages { .. } => Parity::Tool("list_messages"),
        Command::ListPendingPermissions { .. } => Parity::Tool("list_permission_requests"),
        Command::AnswerPermission { .. } => Parity::Tool("answer_permission"),
        Command::ListProviders | Command::ProviderStatuses | Command::ProviderStatus { .. } => {
            Parity::Tool("list_providers")
        }
        Command::ListModels { .. } | Command::RefreshModels { .. } => Parity::Tool("list_models"),
        Command::GetModelSettings { .. } => Parity::Tool("get_model_settings"),
        Command::SetProjectModels { .. } => Parity::Tool("set_project_models"),
        Command::SetRoleModel { .. } => Parity::Tool("set_role_model"),
        Command::ListProjects | Command::CreateProject { .. } | Command::InspectFolder { .. } => {
            Parity::UiOnly("outside one project's scope; client toolset later")
        }
        Command::DeleteProject { .. } => Parity::UiOnly("destructive; user only"),
        Command::SetProjectCoordinatorEdits { .. } => {
            Parity::UiOnly("user consent switch; an agent must not grant itself rights")
        }
        Command::SetProjectIconImage { .. } => {
            Parity::UiOnly("binary upload from the user's disk; the coordinator uses emoji icons")
        }
        Command::GetProjectIcon { .. } => {
            Parity::UiOnly("binary fetch for rendering; get_project describes the icon")
        }
        Command::CreateFirstCommit { .. } => {
            Parity::UiOnly("writes a commit in the user's repo; user consent")
        }
        Command::SendToCoordinator { .. } => {
            Parity::UiOnly("the user's own channel to the coordinator")
        }
        Command::Doctor => Parity::UiOnly("diagnostics screen; list_providers covers the facts"),
        Command::SetGlobalModels { .. } => {
            Parity::UiOnly("machine-wide setting, outside one project")
        }
        Command::ResolveModel { .. } => {
            Parity::UiOnly("derived view; get_model_settings shows resolved models")
        }
        Command::ProviderUseBinary { .. }
        | Command::ProviderSetApiKey { .. }
        | Command::ProviderClearApiKey { .. }
        | Command::ProviderInstall { .. }
        | Command::ProviderCancelInstall { .. }
        | Command::ProviderUpdate { .. }
        | Command::ProviderRemove { .. }
        | Command::ProviderSignIn { .. }
        | Command::ProviderSignInReopen { .. }
        | Command::ProviderSignInCancel { .. }
        | Command::ProviderSignOut { .. }
        | Command::ProviderSignOutEverywhere { .. } => {
            Parity::UiOnly("machine-level installs and accounts; user consent")
        }
        Command::Shutdown => Parity::UiOnly("stops the daemon the coordinator runs in"),
        Command::ListCommands { .. } => Parity::Tool("list_commands"),
        Command::GetCommandOutput { .. } => Parity::Tool("command_output"),
        Command::KillCommand { .. } => Parity::Tool("kill_command"),
        Command::CancelCommand { .. } => Parity::Tool("cancel_command"),
        Command::MoveCommandToFront { .. } => Parity::Tool("move_command_to_front"),
        Command::SetCommandLimits { .. } => Parity::Tool("set_command_limits"),
        Command::GetSystemLoad => Parity::Tool("get_system_load"),
        Command::GetPanicPreview | Command::Panic => {
            Parity::UiOnly("destructive device-wide stop; UI-only")
        }
        Command::ListBackups
        | Command::CreateBackup
        | Command::RestoreBackup { .. }
        | Command::SetBackupKeepDaily { .. } => {
            Parity::UiOnly("device-wide data; restore replaces every project")
        }
        Command::ListLimits => Parity::UiOnly("device-wide provider limits"),
    }
}

fn command_kind_name(command: &Command) -> &'static str {
    match command {
        Command::ListProjects => "ListProjects",
        Command::CreateProject { .. } => "CreateProject",
        Command::InspectFolder { .. } => "InspectFolder",
        Command::RescanProject { .. } => "RescanProject",
        Command::SetProjectIsolation { .. } => "SetProjectIsolation",
        Command::CreateFirstCommit { .. } => "CreateFirstCommit",
        Command::UpdateProject { .. } => "UpdateProject",
        Command::SetProjectIconImage { .. } => "SetProjectIconImage",
        Command::GetProjectIcon { .. } => "GetProjectIcon",
        Command::UndoProjectIdentity { .. } => "UndoProjectIdentity",
        Command::SetProjectCoordinatorEdits { .. } => "SetProjectCoordinatorEdits",
        Command::DeleteProject { .. } => "DeleteProject",
        Command::ListAgents { .. } => "ListAgents",
        Command::SpawnAgent { .. } => "SpawnAgent",
        Command::SendInput { .. } => "SendInput",
        Command::PauseAgent { .. } => "PauseAgent",
        Command::ResumeAgent { .. } => "ResumeAgent",
        Command::ResumeAgentNow { .. } => "ResumeAgentNow",
        Command::StopAgent { .. } => "StopAgent",
        Command::TailEvents { .. } => "TailEvents",
        Command::SetPermissionMode { .. } => "SetPermissionMode",
        Command::SendToCoordinator { .. } => "SendToCoordinator",
        Command::ListTasks { .. } => "ListTasks",
        Command::GetTaskReview { .. } => "GetTaskReview",
        Command::ApproveTask { .. } => "ApproveTask",
        Command::SendBackTask { .. } => "SendBackTask",
        Command::ListCheckpoints { .. } => "ListCheckpoints",
        Command::CreateCheckpoint { .. } => "CreateCheckpoint",
        Command::CheckpointDiff { .. } => "CheckpointDiff",
        Command::RollbackCheckpoint { .. } => "RollbackCheckpoint",
        Command::ListMessages { .. } => "ListMessages",
        Command::ListPendingPermissions { .. } => "ListPendingPermissions",
        Command::AnswerPermission { .. } => "AnswerPermission",
        Command::Doctor => "Doctor",
        Command::ListProviders => "ListProviders",
        Command::ListModels { .. } => "ListModels",
        Command::RefreshModels { .. } => "RefreshModels",
        Command::GetModelSettings { .. } => "GetModelSettings",
        Command::SetGlobalModels { .. } => "SetGlobalModels",
        Command::SetProjectModels { .. } => "SetProjectModels",
        Command::SetRoleModel { .. } => "SetRoleModel",
        Command::ResolveModel { .. } => "ResolveModel",
        Command::ProviderStatuses => "ProviderStatuses",
        Command::ProviderStatus { .. } => "ProviderStatus",
        Command::ProviderUseBinary { .. } => "ProviderUseBinary",
        Command::ProviderSetApiKey { .. } => "ProviderSetApiKey",
        Command::ProviderClearApiKey { .. } => "ProviderClearApiKey",
        Command::ProviderInstall { .. } => "ProviderInstall",
        Command::ProviderCancelInstall { .. } => "ProviderCancelInstall",
        Command::ProviderUpdate { .. } => "ProviderUpdate",
        Command::ProviderRemove { .. } => "ProviderRemove",
        Command::ProviderSignIn { .. } => "ProviderSignIn",
        Command::ProviderSignInReopen { .. } => "ProviderSignInReopen",
        Command::ProviderSignInCancel { .. } => "ProviderSignInCancel",
        Command::ProviderSignOut { .. } => "ProviderSignOut",
        Command::ProviderSignOutEverywhere { .. } => "ProviderSignOutEverywhere",
        Command::Shutdown => "Shutdown",
        Command::ListCommands { .. } => "ListCommands",
        Command::GetCommandOutput { .. } => "GetCommandOutput",
        Command::KillCommand { .. } => "KillCommand",
        Command::CancelCommand { .. } => "CancelCommand",
        Command::MoveCommandToFront { .. } => "MoveCommandToFront",
        Command::SetCommandLimits { .. } => "SetCommandLimits",
        Command::GetSystemLoad => "GetSystemLoad",
        Command::GetPanicPreview => "GetPanicPreview",
        Command::Panic => "Panic",
        Command::ListBackups => "ListBackups",
        Command::CreateBackup => "CreateBackup",
        Command::RestoreBackup { .. } => "RestoreBackup",
        Command::SetBackupKeepDaily { .. } => "SetBackupKeepDaily",
        Command::ListLimits => "ListLimits",
    }
}

#[allow(clippy::too_many_lines)]
fn sample_commands() -> Vec<Command> {
    let project = WireProjectId::new("00000000-0000-0000-0000-000000000001");
    let agent = WireAgentId::new("00000000-0000-0000-0000-000000000002");
    let model = ModelChoice {
        provider: "fake".into(),
        model: "m".into(),
        reasoning_effort: None,
    };
    let defaults = WireDefaults {
        coordinator: model.clone(),
        worker: model.clone(),
    };
    vec![
        Command::ListProjects,
        Command::CreateProject {
            name: "n".into(),
            path: "/tmp".into(),
            description: None,
            icon: None,
        },
        Command::InspectFolder {
            path: "/tmp".into(),
        },
        Command::RescanProject {
            id: project.clone(),
        },
        Command::SetProjectIsolation {
            id: project.clone(),
            isolation: IsolationMode::InPlace,
        },
        Command::CreateFirstCommit {
            id: project.clone(),
            repo: RepoId::new("00000000-0000-0000-0000-000000000003"),
        },
        Command::UpdateProject {
            id: project.clone(),
            name: None,
            description: None,
            icon: None::<ProjectIconInput>,
        },
        Command::SetProjectIconImage {
            id: project.clone(),
            path: "/tmp/x.png".into(),
        },
        Command::GetProjectIcon {
            id: project.clone(),
        },
        Command::UndoProjectIdentity {
            id: project.clone(),
        },
        Command::SetProjectCoordinatorEdits {
            id: project.clone(),
            enabled: true,
        },
        Command::DeleteProject {
            project: project.clone(),
        },
        Command::ListAgents {
            project: project.clone(),
        },
        Command::SpawnAgent {
            project: project.clone(),
            agent: NewAgent {
                name: "a".into(),
                role: "r".into(),
                kind: WireAgentKind::Worker,
                model: model.clone(),
                permission_mode: WirePermissionMode::Manual,
                task: None::<TaskId>,
            },
        },
        Command::SendInput {
            agent: agent.clone(),
            text: "hi".into(),
        },
        Command::PauseAgent {
            agent: agent.clone(),
        },
        Command::ResumeAgent {
            agent: agent.clone(),
        },
        Command::StopAgent {
            agent: agent.clone(),
        },
        Command::TailEvents {
            agent: agent.clone(),
            after_seq: 0,
            limit: 10,
        },
        Command::SetPermissionMode {
            agent: agent.clone(),
            mode: WirePermissionMode::Manual,
        },
        Command::SendToCoordinator {
            project: project.clone(),
            text: "hi".into(),
            permission_mode: None,
        },
        Command::ListTasks {
            project: project.clone(),
        },
        Command::GetTaskReview {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::ApproveTask {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::SendBackTask {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            comment: "please fix".into(),
        },
        Command::ListCheckpoints {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::CreateCheckpoint {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            label: "Manual checkpoint".into(),
        },
        Command::CheckpointDiff {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            number: 1,
        },
        Command::RollbackCheckpoint {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            number: 1,
        },
        Command::ListMessages {
            project: project.clone(),
            limit: 10,
        },
        Command::ListPendingPermissions {
            project: project.clone(),
        },
        Command::AnswerPermission {
            request: PermissionRequestId::new("00000000-0000-0000-0000-000000000004"),
            option_id: "allow".into(),
        },
        Command::Doctor,
        Command::ListProviders,
        Command::ListModels {
            provider: "fake".into(),
        },
        Command::RefreshModels {
            provider: "fake".into(),
        },
        Command::GetModelSettings {
            project: Some(project.clone()),
        },
        Command::SetGlobalModels {
            defaults: defaults.clone(),
        },
        Command::SetProjectModels {
            project: project.clone(),
            defaults: Some(defaults),
        },
        Command::SetRoleModel {
            project: project.clone(),
            role: "core".into(),
            model: Some(model),
        },
        Command::ResolveModel {
            project,
            role: "core".into(),
            kind: WireAgentKind::Worker,
        },
        Command::ProviderStatuses,
        Command::ProviderStatus {
            provider: "fake".into(),
        },
        Command::ProviderUseBinary {
            provider: "fake".into(),
            path: "/bin/x".into(),
        },
        Command::ProviderSetApiKey {
            provider: "fake".into(),
            key: kas_protocol::SensitiveString::new("k"),
        },
        Command::ProviderClearApiKey {
            provider: "fake".into(),
        },
        Command::ProviderInstall {
            provider: "fake".into(),
        },
        Command::ProviderCancelInstall {
            provider: "fake".into(),
        },
        Command::ProviderUpdate {
            provider: "fake".into(),
        },
        Command::ProviderRemove {
            provider: "fake".into(),
        },
        Command::ProviderSignIn {
            provider: "fake".into(),
        },
        Command::ProviderSignInReopen {
            provider: "fake".into(),
        },
        Command::ProviderSignInCancel {
            provider: "fake".into(),
        },
        Command::ProviderSignOut {
            provider: "fake".into(),
        },
        Command::ProviderSignOutEverywhere {
            provider: "fake".into(),
        },
        Command::Shutdown,
        Command::ListCommands {
            project: Some(WireProjectId::new("00000000-0000-0000-0000-000000000001")),
            agent: None,
            include_finished: false,
        },
        Command::GetCommandOutput {
            id: CommandId::new("00000000-0000-0000-0000-000000000010"),
            tail: Some(50),
        },
        Command::KillCommand {
            id: CommandId::new("00000000-0000-0000-0000-000000000010"),
            reason: None,
        },
        Command::CancelCommand {
            id: CommandId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::MoveCommandToFront {
            id: CommandId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::SetCommandLimits {
            limits: CommandLimits {
                heavy_cap: 2,
                min_ram_available_percent: 15,
                max_cpu_percent: 90,
                act_ram_percent: 95,
                memory_policy: kas_protocol::MemoryPolicy::Ask,
            },
        },
        Command::GetSystemLoad,
        Command::GetPanicPreview,
        Command::Panic,
        Command::ListBackups,
        Command::CreateBackup,
        Command::RestoreBackup {
            name: "kas-20200101-000000-manual-v9.db".into(),
        },
        Command::SetBackupKeepDaily { keep: 7 },
        Command::ListLimits,
        Command::ResumeAgentNow {
            agent: agent.clone(),
        },
    ]
}

#[test]
fn every_command_classified_exactly_once() {
    let samples = sample_commands();
    let mut seen = HashMap::new();
    for command in &samples {
        let name = command_kind_name(command);
        let parity = classify(command);
        assert!(
            seen.insert(name, parity).is_none(),
            "duplicate Command kind {name}"
        );
        if let Parity::UiOnly(reason) = parity {
            assert!(
                !reason.is_empty(),
                "{name} UI-only reason must be non-empty"
            );
        }
    }
    assert_eq!(
        seen.len(),
        samples.len(),
        "sample_commands must list each Command variant once"
    );
}

#[tokio::test]
async fn every_mapped_tool_is_in_coordinator_tools_list() {
    let fx = fixture("kas-mcp-parity-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let _ = post_ok(router.clone(), "tok", INIT_BODY).await;
    let listed = post_ok(router, "tok", LIST_BODY).await;
    let names = tool_names(&listed);
    let mut required = HashSet::new();
    for command in sample_commands() {
        if let Parity::Tool(tool) = classify(&command) {
            required.insert(tool);
        }
    }
    for tool in required {
        assert!(
            names.iter().any(|name| name == tool),
            "mapped tool `{tool}` missing from coordinator tools/list: {names:?}"
        );
    }
}
