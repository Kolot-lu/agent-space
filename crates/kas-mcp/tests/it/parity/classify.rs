//! Maps each UI [`Command`] to an MCP tool or UI-only reason.

use kas_protocol::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Parity {
    Tool(&'static str),
    UiOnly(&'static str),
}

/// Exhaustive classification: a new [`Command`] variant fails to compile until listed.
pub(crate) fn classify(command: &Command) -> Parity {
    classify_tool(command)
        .or_else(|| transfer_ui_only(command))
        .or_else(|| sessions_ui_only(command))
        .unwrap_or_else(|| classify_ui_only(command))
}

#[allow(clippy::too_many_lines)]
fn classify_tool(command: &Command) -> Option<Parity> {
    Some(match command {
        // storage_path on UpdateProject is UI-only: a user setting, not an identity edit.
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
        Command::RemoveAgent { .. } => Parity::Tool("remove_agent"),
        Command::SleepAgent { .. } => Parity::Tool("sleep_agent"),
        Command::TailEvents { .. } => Parity::Tool("get_agent_output"),
        Command::SetPermissionMode { .. } => Parity::Tool("set_permission_mode"),
        Command::SetAgentModel { .. } => Parity::Tool("set_agent_model"),
        Command::ListTasks { .. } => Parity::Tool("list_tasks"),
        Command::GetOverlaps { .. } => Parity::Tool("get_overlaps"),
        Command::ListPreviewServers { .. } => Parity::Tool("list_preview_servers"),
        Command::WatchPreview { .. } => Parity::UiOnly(
            "per-connection watch that speeds up the UI's scans; no MCP session state",
        ),
        Command::CapturePreviewScreenshot { .. } => Parity::Tool("capture_preview_screenshot"),
        Command::ListPreviewScreenshots { .. } => Parity::UiOnly(
            "the Preview tab's gallery; capture_preview_screenshot returns the id it needs",
        ),
        Command::GetPreviewSettings | Command::SetPreviewSettings { .. } => {
            Parity::UiOnly("browser path is a user setting")
        }
        Command::GetMergeQueue { .. } => Parity::Tool("get_merge_queue"),
        Command::CancelMerge { .. } => Parity::Tool("cancel_merge"),
        Command::RetryMerge { .. } => Parity::Tool("retry_merge"),
        Command::SetMergeChecks { .. } => Parity::Tool("set_merge_checks"),
        Command::GetForge { .. } => Parity::Tool("get_forge_status"),
        Command::SyncForgeNow { .. } => Parity::Tool("sync_forge_now"),
        Command::GetTaskReview { .. } => Parity::Tool("get_task_review"),
        Command::ApproveTask { .. }
        | Command::SendBackTask { .. }
        | Command::CancelTask { .. }
        | Command::ReopenTask { .. } => Parity::Tool("update_task"),
        Command::EditTask { .. } => Parity::Tool("edit_task"),
        Command::LinkTasks { .. } => Parity::Tool("link_tasks"),
        Command::AddTaskDecision { .. } => Parity::Tool("add_task_decision"),
        Command::RemoveTaskDecision { .. } => Parity::Tool("remove_task_decision"),
        Command::GetTaskTimeline { .. } => Parity::UiOnly("Tasks timeline screen; UI-only"),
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
        Command::ListCommands { .. } => Parity::Tool("list_commands"),
        Command::GetCommandOutput { .. } => Parity::Tool("command_output"),
        Command::KillCommand { .. } => Parity::Tool("kill_command"),
        Command::CancelCommand { .. } => Parity::Tool("cancel_command"),
        Command::MoveCommandToFront { .. } => Parity::Tool("move_command_to_front"),
        Command::SetCommandLimits { .. } => Parity::Tool("set_command_limits"),
        Command::GetSystemLoad => Parity::Tool("get_system_load"),
        Command::GetAttachments { .. } => Parity::Tool("get_attachment"),
        Command::SearchMemory { .. } => Parity::Tool("search_memory"),
        Command::GetMemoryRecord { .. } | Command::GetRule { .. } => {
            Parity::Tool("get_memory_record")
        }
        Command::RememberMemoryRecord { .. } => Parity::Tool("remember"),
        Command::SupersedeMemoryRecord { .. } => Parity::Tool("supersede"),
        Command::RetireMemoryRecord { .. } => Parity::Tool("retire_memory"),
        Command::GetStorage { .. } => Parity::Tool("get_storage"),
        Command::CleanupStorage { .. } => Parity::Tool("cleanup_storage"),
        Command::GetPlanOverview { .. } => Parity::Tool("get_plan_overview"),
        Command::GetPlanNode { .. } => Parity::Tool("get_plan_node"),
        Command::GetPlanPhase { .. } => Parity::Tool("get_phase"),
        Command::GetPlanProgress { .. } => Parity::Tool("get_progress"),
        Command::UpsertPlanNode { .. } => Parity::Tool("upsert_plan_node"),
        Command::DeletePlanNode { .. } => Parity::Tool("delete_plan_node"),
        Command::LinkPlanNodes { .. } => Parity::Tool("link_nodes"),
        Command::UnlinkPlanNodes { .. } => Parity::Tool("unlink_nodes"),
        Command::UpsertPlanPhase { .. } => Parity::Tool("upsert_phase"),
        Command::DeletePlanPhase { .. } => Parity::Tool("delete_phase"),
        Command::SetTaskPlan { .. } => Parity::Tool("set_task_plan"),
        Command::ListRules { .. } => Parity::Tool("get_rules"),
        Command::RetireRule { .. } => Parity::Tool("retire_rule"),
        Command::ListStaleRules { .. } => Parity::Tool("list_stale_rules"),
        Command::GetTaskContext { .. } => Parity::Tool("get_task_context"),
        Command::GetAutonomy { .. } => Parity::Tool("get_autonomy"),
        Command::ListSecrets { .. } => Parity::Tool("list_secrets"),
        Command::ListQuestions { .. } => Parity::Tool("list_questions"),
        Command::AnswerQuestion { .. } => Parity::Tool("answer_question"),
        Command::EscalateQuestion { .. } => Parity::Tool("escalate_question"),
        Command::ListChangesets { .. } | Command::GetProjectSettings { .. } => {
            Parity::Tool("get_project_settings")
        }
        Command::GetChangeset { .. } => Parity::Tool("changeset_status"),
        Command::ProposeChanges { .. } => Parity::Tool("propose_settings_change"),
        Command::UndoChange { .. } => Parity::Tool("undo_change"),
        Command::OnboardProject { .. } => Parity::Tool("onboard_project"),
        Command::ListTemplates => Parity::Tool("list_templates"),
        Command::PreviewTemplate { .. } => Parity::Tool("preview_template"),
        Command::ApplyTemplate { .. } => Parity::Tool("apply_template"),
        Command::GetTemplate { .. } => {
            Parity::UiOnly("detail view; list_templates and preview_template cover the facts")
        }
        Command::ImportTemplate { .. } | Command::ExportProjectTemplate { .. } => {
            Parity::UiOnly("file paths and git on the user's machine")
        }
        Command::RemoveTemplate { .. } => Parity::UiOnly("deletes a user's saved template"),
        Command::GetOnboardingFindings { .. } => Parity::Tool("get_onboarding_findings"),
        Command::GetOnboardingStatus { .. } => Parity::Tool("get_project_settings"),
        Command::ListFeed { .. } | Command::ListReports { .. } => Parity::UiOnly(
            "project feed and reports for the app; post_status is the MCP write side",
        ),
        Command::SetAutonomyPolicy { .. }
        | Command::PauseAutonomy { .. }
        | Command::ResumeAutonomy { .. } => {
            Parity::UiOnly("autonomy policy, pause and resume are user controls")
        }
        Command::CreateSecret { .. }
        | Command::UpdateSecret { .. }
        | Command::DeleteSecret { .. }
        | Command::ListSecretUses { .. }
        | Command::SetSecretRoles { .. }
        | Command::RevealSecret { .. }
        | Command::RotateSecret { .. }
        | Command::AllowSecretOnce { .. }
        | Command::DenySecretGrant { .. }
        | Command::RestartCommands { .. } => {
            Parity::UiOnly("secret values and .env import are user flows")
        }
        Command::GetQuestion { .. } | Command::CancelQuestion { .. } => {
            Parity::UiOnly("question detail and cancel are user flows")
        }
        Command::ApproveChange { .. }
        | Command::RejectChange { .. }
        | Command::RetryChange { .. } => {
            Parity::UiOnly("the user approves, rejects and retries settings changes")
        }
        _ => return None,
    })
}

fn usage_ui_only(command: &Command) -> Option<Parity> {
    match command {
        Command::GetUsageSummary { .. }
        | Command::ListBudgets { .. }
        | Command::SaveBudget { .. }
        | Command::DeleteBudget { .. } => Some(Parity::UiOnly(
            "token budgets are user controls; agents use get_usage",
        )),
        Command::GetModelStats { .. } => Some(Parity::UiOnly(
            "model stats page is a user view; agents use get_model_stats",
        )),
        Command::GetReviewerPolicy { .. }
        | Command::SetReviewerPolicy { .. }
        | Command::ListTaskReviews { .. } => Some(Parity::UiOnly(
            "reviewer policy and stored findings are user controls; agents use get_review",
        )),
        Command::AddRepo { .. }
        | Command::RemoveRepo { .. }
        | Command::GetRepoStatus { .. }
        | Command::ListRepoFiles { .. } => Some(Parity::UiOnly(
            "repository add, remove, status and file lookup are user flows",
        )),
        Command::GetNotifySettings | Command::SetNotifyEvent { .. } => Some(Parity::UiOnly(
            "OS notification switches are a user setting",
        )),
        _ => None,
    }
}

fn transfer_ui_only(command: &Command) -> Option<Parity> {
    match command {
        Command::BeginUpload { .. }
        | Command::UploadChunk { .. }
        | Command::FinishUpload { .. }
        | Command::CancelUpload { .. }
        | Command::BeginDownload { .. }
        | Command::DownloadChunk { .. }
        | Command::FinishDownload { .. } => Some(Parity::UiOnly("binary transfer")),
        _ => None,
    }
}

fn rules_ui_only(command: &Command) -> Option<Parity> {
    Some(match command {
        Command::AddRule { .. } => Parity::UiOnly("only the user adds active rules"),
        Command::ApproveRule { .. } | Command::ImportRules { .. } => {
            Parity::UiOnly("only the user activates rules")
        }
        Command::RejectRule { .. } => Parity::UiOnly("user decision on a proposal"),
        Command::RestoreRule { .. } => Parity::UiOnly("the user restores a retired rule"),
        Command::UndoRuleBatch { .. } | Command::GetLastRuleBatch { .. } => {
            Parity::UiOnly("the user undoes a coordinator batch")
        }
        Command::EditRule { .. } => Parity::UiOnly("changing an active rule needs the user"),
        Command::ConfirmRule { .. } => Parity::UiOnly("user confirmation"),
        Command::ListRuleConflicts { .. } => Parity::UiOnly("review aid"),
        Command::CheckRule { .. } => Parity::UiOnly("form check while typing"),
        Command::ListRuleImportSources { .. } | Command::PreviewRuleImport { .. } => {
            Parity::UiOnly("import is a user flow")
        }
        Command::ExportRules { .. } => Parity::UiOnly("user export"),
        Command::SetRuleChecks { .. } => Parity::UiOnly("changing enforcement needs the user"),
        _ => return None,
    })
}

fn sessions_ui_only(command: &Command) -> Option<Parity> {
    Some(match command {
        Command::WakeAgent { .. } | Command::StartQueuedNow { .. } => {
            Parity::UiOnly("user overrides; agents wake by send_input and queue automatically")
        }
        Command::ListQueuedPrompts { .. }
        | Command::UpdateQueuedPrompt { .. }
        | Command::RemoveQueuedPrompt { .. }
        | Command::ClearPromptQueue { .. }
        | Command::SendQueuedNow { .. } => {
            Parity::UiOnly("the user's own queued chat messages; send_input queues automatically")
        }
        Command::GetSessionPolicy | Command::SetSessionPolicy { .. } | Command::GetSessionSlots => {
            Parity::UiOnly("session settings; agents read slots via get_system_load")
        }
        _ => return None,
    })
}

fn git_setup_ui_only(command: &Command) -> Option<Parity> {
    Some(match command {
        Command::GetGitSetup | Command::InstallGit | Command::SetGitIdentity { .. } => {
            Parity::UiOnly("device setup; agents never install git or change the user's identity")
        }
        _ => return None,
    })
}

#[allow(clippy::too_many_lines)]
fn classify_ui_only(command: &Command) -> Parity {
    if let Some(parity) = mcp_settings_ui_only(command) {
        return parity;
    }
    if let Some(parity) = skill_settings_ui_only(command) {
        return parity;
    }
    if let Some(parity) = usage_ui_only(command) {
        return parity;
    }
    if let Some(parity) = rules_ui_only(command) {
        return parity;
    }
    if let Some(parity) = data_ui_only(command).or_else(|| git_setup_ui_only(command)) {
        return parity;
    }
    match command {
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
        Command::SetRepoRoles { .. }
        | Command::SetRepoAccess { .. }
        | Command::ResetRepoAccess { .. }
        | Command::SetPrimaryRepo { .. } => {
            Parity::UiOnly("the user assigns repo roles, repo access and the primary repo")
        }
        Command::SendToCoordinator { .. } => {
            Parity::UiOnly("the user's own channel to the coordinator")
        }
        Command::SetForge { .. }
        | Command::VerifyForge { .. }
        | Command::DisconnectForge { .. } => Parity::UiOnly(
            "connection, token and options are user settings; consent stays with the user",
        ),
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
        Command::Shutdown { .. }
        | Command::SetKeepRunning { .. }
        | Command::GetPendingWork
        | Command::GetPanicPreview
        | Command::Panic => Parity::UiOnly("daemon lifecycle and device-wide stops; user only"),
        Command::ListLimits => Parity::UiOnly("device-wide provider limits"),
        Command::ListAccountUsage | Command::RefreshAccountUsage => Parity::UiOnly("device usage"),
        Command::AddAttachment { .. }
        | Command::AddAttachmentFromPath { .. }
        | Command::GetAttachmentContent { .. } => {
            Parity::UiOnly("uploads and previews come from the user")
        }
        Command::MemoryStatus { .. } => {
            Parity::UiOnly("memory health for the settings screen; agents use get_project_overview")
        }
        Command::SetSemanticSearch { .. }
        | Command::SetFastIndexing { .. }
        | Command::SetLightLane { .. } => Parity::UiOnly(
            "user-owned device settings (model download, CPU use); agents must not toggle them",
        ),
        Command::GetSemanticSearch => {
            Parity::UiOnly("device-wide semantic-search status for the settings screen")
        }
        Command::GetResources | Command::SetDeviceProfile { .. } | Command::UseAutomaticLimits => {
            Parity::UiOnly("device profile and automatic limits; like semantic search")
        }
        Command::RescanStorage { .. } => {
            Parity::UiOnly("storage screen refresh; agents use the cached get_storage report")
        }
        Command::DismissStorageRequest { .. } | Command::SetBuildBudget { .. } => {
            Parity::UiOnly("the user's own storage decisions")
        }
        Command::GetPlanLayout { .. } => Parity::UiOnly("canvas geometry"),
        other if classify_tool(other).is_some() => Parity::UiOnly("mapped by classify_tool"),
        _ => Parity::UiOnly("unclassified"),
    }
}

fn data_ui_only(command: &Command) -> Option<Parity> {
    Some(match command {
        Command::ListBackups
        | Command::CreateBackup
        | Command::RestoreBackup { .. }
        | Command::SetBackupKeepDaily { .. } => {
            Parity::UiOnly("device-wide data; restore replaces every project")
        }
        Command::GetUpdateStatus
        | Command::CheckForUpdate
        | Command::ApplyUpdate { .. }
        | Command::CancelUpdate
        | Command::SetUpdateSettings { .. } => {
            Parity::UiOnly("replaces the daemon binary; the user decides in the app")
        }
        Command::ExportProjects { .. }
        | Command::CancelExport
        | Command::InspectArchive { .. }
        | Command::ImportArchive { .. } => {
            Parity::UiOnly("project archives move data between computers; the user picks the files")
        }
        Command::ProjectMovePreflight { .. }
        | Command::StartProjectMove { .. }
        | Command::GetProjectMove { .. }
        | Command::CancelProjectMove { .. }
        | Command::FinishProjectMove { .. }
        | Command::ClearProjectMoved { .. }
        | Command::ProjectMoveTargetCheck { .. }
        | Command::BeginMoveUpload { .. }
        | Command::FinishMoveUpload { .. }
        | Command::ImportMovedProject { .. }
        | Command::DiscardMovedProject { .. } => Parity::UiOnly(
            "the app moves a project between devices; the coordinator only proposes it",
        ),
        _ => return None,
    })
}

fn mcp_settings_ui_only(command: &Command) -> Option<Parity> {
    Some(match command {
        Command::ListMcpServers { .. } | Command::ListMcpCatalog | Command::ParseMcpJson { .. } => {
            Parity::UiOnly("MCP settings reads; agents use list_mcp_servers")
        }
        Command::AddMcpServer { .. }
        | Command::UpdateMcpServer { .. }
        | Command::RemoveMcpServer { .. }
        | Command::SetMcpServerEnabled { .. }
        | Command::AddMcpServersFromJson { .. } => Parity::UiOnly(
            "the user edits project MCP servers; agents propose via request_mcp_server",
        ),
        _ => return None,
    })
}

fn skill_settings_ui_only(command: &Command) -> Option<Parity> {
    Some(match command {
        Command::ListSkills { .. } => {
            Parity::UiOnly("skill settings reads; agents use list_skills")
        }
        Command::AddSkill { .. }
        | Command::RefreshSkill { .. }
        | Command::RemoveSkill { .. }
        | Command::SetSkillRoles { .. } => Parity::UiOnly(
            "the user edits project skills; agents use list_skills, attach_skill and get_skill",
        ),
        Command::ListPairedClients
        | Command::RevokeClient { .. }
        | Command::SetDevicePermission { .. }
        | Command::CreatePairingCode { .. }
        | Command::ListRemoteAudit { .. } => {
            Parity::UiOnly("remote device pairing and audit are user controls")
        }
        Command::BrowseDirs { .. } | Command::CloneRepo { .. } | Command::CreateDir { .. } => {
            Parity::UiOnly("the user picks or clones a project folder on a device")
        }
        _ => return None,
    })
}

#[allow(clippy::too_many_lines)]
pub(crate) fn command_kind_name(command: &Command) -> &'static str {
    match command {
        Command::ListProjects => "ListProjects",
        Command::CreateProject { .. } => "CreateProject",
        Command::InspectFolder { .. } => "InspectFolder",
        Command::RescanProject { .. } => "RescanProject",
        Command::SetProjectIsolation { .. } => "SetProjectIsolation",
        Command::CreateFirstCommit { .. } => "CreateFirstCommit",
        Command::SetRepoRoles { .. } => "SetRepoRoles",
        Command::SetRepoAccess { .. } => "SetRepoAccess",
        Command::ResetRepoAccess { .. } => "ResetRepoAccess",
        Command::SetPrimaryRepo { .. } => "SetPrimaryRepo",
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
        Command::RemoveAgent { .. } => "RemoveAgent",
        Command::SleepAgent { .. } => "SleepAgent",
        Command::WakeAgent { .. } => "WakeAgent",
        Command::StartQueuedNow { .. } => "StartQueuedNow",
        Command::ListQueuedPrompts { .. } => "ListQueuedPrompts",
        Command::UpdateQueuedPrompt { .. } => "UpdateQueuedPrompt",
        Command::RemoveQueuedPrompt { .. } => "RemoveQueuedPrompt",
        Command::ClearPromptQueue { .. } => "ClearPromptQueue",
        Command::SendQueuedNow { .. } => "SendQueuedNow",
        Command::TailEvents { .. } => "TailEvents",
        Command::SetPermissionMode { .. } => "SetPermissionMode",
        Command::SetAgentModel { .. } => "SetAgentModel",
        Command::SendToCoordinator { .. } => "SendToCoordinator",
        Command::ListTasks { .. } => "ListTasks",
        Command::GetOverlaps { .. } => "GetOverlaps",
        Command::ListPreviewServers { .. } => "ListPreviewServers",
        Command::WatchPreview { .. } => "WatchPreview",
        Command::CapturePreviewScreenshot { .. } => "CapturePreviewScreenshot",
        Command::ListPreviewScreenshots { .. } => "ListPreviewScreenshots",
        Command::GetPreviewSettings => "GetPreviewSettings",
        Command::SetPreviewSettings { .. } => "SetPreviewSettings",
        Command::GetMergeQueue { .. } => "GetMergeQueue",
        Command::CancelMerge { .. } => "CancelMerge",
        Command::RetryMerge { .. } => "RetryMerge",
        Command::SetMergeChecks { .. } => "SetMergeChecks",
        Command::GetForge { .. } => "GetForge",
        Command::SetForge { .. } => "SetForge",
        Command::VerifyForge { .. } => "VerifyForge",
        Command::DisconnectForge { .. } => "DisconnectForge",
        Command::SyncForgeNow { .. } => "SyncForgeNow",
        Command::GetTaskReview { .. } => "GetTaskReview",
        Command::ApproveTask { .. } => "ApproveTask",
        Command::SendBackTask { .. } => "SendBackTask",
        Command::EditTask { .. } => "EditTask",
        Command::LinkTasks { .. } => "LinkTasks",
        Command::AddTaskDecision { .. } => "AddTaskDecision",
        Command::RemoveTaskDecision { .. } => "RemoveTaskDecision",
        Command::CancelTask { .. } => "CancelTask",
        Command::ReopenTask { .. } => "ReopenTask",
        Command::GetTaskTimeline { .. } => "GetTaskTimeline",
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
        Command::Shutdown { .. } => "Shutdown",
        Command::SetKeepRunning { .. } => "SetKeepRunning",
        Command::GetPendingWork => "GetPendingWork",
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
        Command::GetUpdateStatus => "GetUpdateStatus",
        Command::CheckForUpdate => "CheckForUpdate",
        Command::ApplyUpdate { .. } => "ApplyUpdate",
        Command::CancelUpdate => "CancelUpdate",
        Command::SetUpdateSettings { .. } => "SetUpdateSettings",
        Command::ExportProjects { .. } => "ExportProjects",
        Command::CancelExport => "CancelExport",
        Command::InspectArchive { .. } => "InspectArchive",
        Command::ImportArchive { .. } => "ImportArchive",
        Command::ProjectMovePreflight { .. } => "ProjectMovePreflight",
        Command::StartProjectMove { .. } => "StartProjectMove",
        Command::GetProjectMove { .. } => "GetProjectMove",
        Command::CancelProjectMove { .. } => "CancelProjectMove",
        Command::FinishProjectMove { .. } => "FinishProjectMove",
        Command::ClearProjectMoved { .. } => "ClearProjectMoved",
        Command::ProjectMoveTargetCheck { .. } => "ProjectMoveTargetCheck",
        Command::BeginMoveUpload { .. } => "BeginMoveUpload",
        Command::FinishMoveUpload { .. } => "FinishMoveUpload",
        Command::ImportMovedProject { .. } => "ImportMovedProject",
        Command::DiscardMovedProject { .. } => "DiscardMovedProject",
        Command::ListLimits => "ListLimits",
        Command::ListAccountUsage => "ListAccountUsage",
        Command::RefreshAccountUsage => "RefreshAccountUsage",
        Command::BeginUpload { .. } => "BeginUpload",
        Command::UploadChunk { .. } => "UploadChunk",
        Command::FinishUpload { .. } => "FinishUpload",
        Command::CancelUpload { .. } => "CancelUpload",
        Command::BeginDownload { .. } => "BeginDownload",
        Command::DownloadChunk { .. } => "DownloadChunk",
        Command::FinishDownload { .. } => "FinishDownload",
        Command::AddAttachment { .. } => "AddAttachment",
        Command::AddAttachmentFromPath { .. } => "AddAttachmentFromPath",
        Command::GetAttachments { .. } => "GetAttachments",
        Command::GetAttachmentContent { .. } => "GetAttachmentContent",
        Command::MemoryStatus { .. } => "MemoryStatus",
        Command::SearchMemory { .. } => "SearchMemory",
        Command::GetMemoryRecord { .. } => "GetMemoryRecord",
        Command::RememberMemoryRecord { .. } => "RememberMemoryRecord",
        Command::SupersedeMemoryRecord { .. } => "SupersedeMemoryRecord",
        Command::RetireMemoryRecord { .. } => "RetireMemoryRecord",
        Command::SetSemanticSearch { .. } => "SetSemanticSearch",
        Command::GetSemanticSearch => "GetSemanticSearch",
        Command::GetNotifySettings => "GetNotifySettings",
        Command::SetNotifyEvent { .. } => "SetNotifyEvent",
        Command::GetResources => "GetResources",
        Command::GetGitSetup => "GetGitSetup",
        Command::InstallGit => "InstallGit",
        Command::SetGitIdentity { .. } => "SetGitIdentity",
        Command::SetDeviceProfile { .. } => "SetDeviceProfile",
        Command::SetFastIndexing { .. } => "SetFastIndexing",
        Command::SetLightLane { .. } => "SetLightLane",
        Command::UseAutomaticLimits => "UseAutomaticLimits",
        Command::GetSessionPolicy => "GetSessionPolicy",
        Command::SetSessionPolicy { .. } => "SetSessionPolicy",
        Command::GetSessionSlots => "GetSessionSlots",
        Command::GetStorage { .. } => "GetStorage",
        Command::CleanupStorage { .. } => "CleanupStorage",
        Command::RescanStorage { .. } => "RescanStorage",
        Command::DismissStorageRequest { .. } => "DismissStorageRequest",
        Command::SetBuildBudget { .. } => "SetBuildBudget",
        Command::GetPlanOverview { .. } => "GetPlanOverview",
        Command::GetPlanNode { .. } => "GetPlanNode",
        Command::GetPlanPhase { .. } => "GetPlanPhase",
        Command::GetPlanProgress { .. } => "GetPlanProgress",
        Command::GetPlanLayout { .. } => "GetPlanLayout",
        Command::UpsertPlanNode { .. } => "UpsertPlanNode",
        Command::DeletePlanNode { .. } => "DeletePlanNode",
        Command::LinkPlanNodes { .. } => "LinkPlanNodes",
        Command::UnlinkPlanNodes { .. } => "UnlinkPlanNodes",
        Command::UpsertPlanPhase { .. } => "UpsertPlanPhase",
        Command::DeletePlanPhase { .. } => "DeletePlanPhase",
        Command::SetTaskPlan { .. } => "SetTaskPlan",
        Command::ListRules { .. } => "ListRules",
        Command::GetRule { .. } => "GetRule",
        Command::AddRule { .. } => "AddRule",
        Command::ApproveRule { .. } => "ApproveRule",
        Command::RejectRule { .. } => "RejectRule",
        Command::RestoreRule { .. } => "RestoreRule",
        Command::UndoRuleBatch { .. } => "UndoRuleBatch",
        Command::GetLastRuleBatch { .. } => "GetLastRuleBatch",
        Command::EditRule { .. } => "EditRule",
        Command::RetireRule { .. } => "RetireRule",
        Command::ConfirmRule { .. } => "ConfirmRule",
        Command::ListStaleRules { .. } => "ListStaleRules",
        Command::ListRuleConflicts { .. } => "ListRuleConflicts",
        Command::CheckRule { .. } => "CheckRule",
        Command::ListRuleImportSources { .. } => "ListRuleImportSources",
        Command::PreviewRuleImport { .. } => "PreviewRuleImport",
        Command::ImportRules { .. } => "ImportRules",
        Command::ExportRules { .. } => "ExportRules",
        Command::SetRuleChecks { .. } => "SetRuleChecks",
        Command::GetTaskContext { .. } => "GetTaskContext",
        Command::ListFeed { .. } => "ListFeed",
        Command::ListReports { .. } => "ListReports",
        Command::GetAutonomy { .. } => "GetAutonomy",
        Command::SetAutonomyPolicy { .. } => "SetAutonomyPolicy",
        Command::PauseAutonomy { .. } => "PauseAutonomy",
        Command::ResumeAutonomy { .. } => "ResumeAutonomy",
        Command::ListSecrets { .. } => "ListSecrets",
        Command::CreateSecret { .. } => "CreateSecret",
        Command::UpdateSecret { .. } => "UpdateSecret",
        Command::DeleteSecret { .. } => "DeleteSecret",
        Command::ListSecretUses { .. } => "ListSecretUses",
        Command::SetSecretRoles { .. } => "SetSecretRoles",
        Command::RevealSecret { .. } => "RevealSecret",
        Command::RotateSecret { .. } => "RotateSecret",
        Command::AllowSecretOnce { .. } => "AllowSecretOnce",
        Command::DenySecretGrant { .. } => "DenySecretGrant",
        Command::RestartCommands { .. } => "RestartCommands",
        Command::AddRepo { .. } => "AddRepo",
        Command::RemoveRepo { .. } => "RemoveRepo",
        Command::GetRepoStatus { .. } => "GetRepoStatus",
        Command::ListRepoFiles { .. } => "ListRepoFiles",
        Command::ListPairedClients => "ListPairedClients",
        Command::RevokeClient { .. } => "RevokeClient",
        Command::SetDevicePermission { .. } => "SetDevicePermission",
        Command::CreatePairingCode { .. } => "CreatePairingCode",
        Command::ListRemoteAudit { .. } => "ListRemoteAudit",
        Command::BrowseDirs { .. } => "BrowseDirs",
        Command::CloneRepo { .. } => "CloneRepo",
        Command::CreateDir { .. } => "CreateDir",
        Command::ListQuestions { .. } => "ListQuestions",
        Command::GetQuestion { .. } => "GetQuestion",
        Command::AnswerQuestion { .. } => "AnswerQuestion",
        Command::EscalateQuestion { .. } => "EscalateQuestion",
        Command::CancelQuestion { .. } => "CancelQuestion",
        Command::ListChangesets { .. } => "ListChangesets",
        Command::GetChangeset { .. } => "GetChangeset",
        Command::ProposeChanges { .. } => "ProposeChanges",
        Command::ApproveChange { .. } => "ApproveChange",
        Command::RejectChange { .. } => "RejectChange",
        Command::RetryChange { .. } => "RetryChange",
        Command::UndoChange { .. } => "UndoChange",
        Command::OnboardProject { .. } => "OnboardProject",
        Command::GetOnboardingFindings { .. } => "GetOnboardingFindings",
        Command::GetOnboardingStatus { .. } => "GetOnboardingStatus",
        Command::ListTemplates => "ListTemplates",
        Command::GetTemplate { .. } => "GetTemplate",
        Command::ImportTemplate { .. } => "ImportTemplate",
        Command::ExportProjectTemplate { .. } => "ExportProjectTemplate",
        Command::PreviewTemplate { .. } => "PreviewTemplate",
        Command::ApplyTemplate { .. } => "ApplyTemplate",
        Command::RemoveTemplate { .. } => "RemoveTemplate",
        Command::GetProjectSettings { .. } => "GetProjectSettings",
        Command::ListMcpServers { .. } => "ListMcpServers",
        Command::AddMcpServer { .. } => "AddMcpServer",
        Command::UpdateMcpServer { .. } => "UpdateMcpServer",
        Command::RemoveMcpServer { .. } => "RemoveMcpServer",
        Command::SetMcpServerEnabled { .. } => "SetMcpServerEnabled",
        Command::ListMcpCatalog => "ListMcpCatalog",
        Command::ParseMcpJson { .. } => "ParseMcpJson",
        Command::AddMcpServersFromJson { .. } => "AddMcpServersFromJson",
        Command::ListSkills { .. } => "ListSkills",
        Command::AddSkill { .. } => "AddSkill",
        Command::RefreshSkill { .. } => "RefreshSkill",
        Command::RemoveSkill { .. } => "RemoveSkill",
        Command::SetSkillRoles { .. } => "SetSkillRoles",
        Command::GetUsageSummary { .. } => "GetUsageSummary",
        Command::ListBudgets { .. } => "ListBudgets",
        Command::SaveBudget { .. } => "SaveBudget",
        Command::DeleteBudget { .. } => "DeleteBudget",
        Command::GetModelStats { .. } => "GetModelStats",
        Command::GetReviewerPolicy { .. } => "GetReviewerPolicy",
        Command::SetReviewerPolicy { .. } => "SetReviewerPolicy",
        Command::ListTaskReviews { .. } => "ListTaskReviews",
    }
}
