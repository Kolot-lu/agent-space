//! One sample [`Command`] per variant for the parity table.

use kas_protocol::{
    AgentId as WireAgentId, AgentKind as WireAgentKind, ChangeKindDto, ChangesetId, Command,
    CommandId, CommandLimits, ForgeMergeOptionsDto, ForgeSettingsDto, IsolationMode, MergeCheckDto,
    MergeEntryId, ModelChoice, ModelDefaults as WireDefaults, NewAgent,
    PermissionMode as WirePermissionMode, PermissionRequestId, ProjectIconInput,
    ProjectId as WireProjectId, QuestionId, QueuedPromptId, RepoId, SecretId, SecretScopeDto,
    SensitiveString, TaskId,
};

#[allow(clippy::too_many_lines)]
pub(crate) fn sample_commands() -> Vec<Command> {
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
        Command::SetRepoRoles {
            project: project.clone(),
            repo: RepoId::new("00000000-0000-0000-0000-000000000003"),
            roles: vec!["core".into()],
        },
        Command::SetRepoAccess {
            project: project.clone(),
            repo: RepoId::new("00000000-0000-0000-0000-000000000003"),
            role: "ui".into(),
            access: kas_protocol::RepoAccess::Read,
        },
        Command::ResetRepoAccess {
            project: project.clone(),
            repo: RepoId::new("00000000-0000-0000-0000-000000000003"),
            role: "ui".into(),
        },
        Command::SetPrimaryRepo {
            project: project.clone(),
            repo: RepoId::new("00000000-0000-0000-0000-000000000003"),
        },
        Command::AddRepo {
            project: project.clone(),
            path: "/tmp/extra".into(),
        },
        Command::RemoveRepo {
            project: project.clone(),
            repo: RepoId::new("00000000-0000-0000-0000-000000000003"),
        },
        Command::GetRepoStatus {
            project: project.clone(),
        },
        Command::ListRepoFiles {
            project: project.clone(),
            query: Some("main".into()),
            limit: Some(10),
        },
        Command::UpdateProject {
            id: project.clone(),
            name: None,
            description: None,
            icon: None::<ProjectIconInput>,
            storage_path: None,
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
            include_removed: false,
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
            attachments: Vec::new(),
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
        Command::RemoveAgent {
            agent: agent.clone(),
            confirm: false,
        },
        Command::SleepAgent {
            agent: agent.clone(),
        },
        Command::WakeAgent {
            agent: agent.clone(),
        },
        Command::StartQueuedNow {
            agent: agent.clone(),
        },
        Command::ListQueuedPrompts {
            agent: agent.clone(),
        },
        Command::UpdateQueuedPrompt {
            prompt: QueuedPromptId::new("00000000-0000-0000-0000-000000000041"),
            text: "edited".into(),
        },
        Command::RemoveQueuedPrompt {
            prompt: QueuedPromptId::new("00000000-0000-0000-0000-000000000041"),
        },
        Command::ClearPromptQueue {
            agent: agent.clone(),
        },
        Command::SendQueuedNow {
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
        Command::SetAgentModel {
            agent: agent.clone(),
            model: "opus".into(),
            reasoning_effort: None,
        },
        Command::SendToCoordinator {
            project: project.clone(),
            text: "hi".into(),
            permission_mode: None,
        },
        Command::ListTasks {
            project: project.clone(),
        },
        Command::GetOverlaps {
            project_id: project.clone(),
        },
        Command::ListPreviewServers {
            agent: agent.clone(),
        },
        Command::WatchPreview {
            agent: agent.clone(),
            on: true,
        },
        Command::CapturePreviewScreenshot {
            agent: agent.clone(),
            port: 5173,
            path: None,
            width: None,
            height: None,
            wait_ms: None,
        },
        Command::ListPreviewScreenshots {
            agent: agent.clone(),
            limit: 10,
        },
        Command::GetPreviewSettings,
        Command::SetPreviewSettings { browser_path: None },
        Command::GetMergeQueue {
            project: project.clone(),
        },
        Command::CancelMerge {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::RetryMerge {
            entry: MergeEntryId::new("00000000-0000-0000-0000-000000000011"),
        },
        Command::SetMergeChecks {
            project: project.clone(),
            repo: RepoId::new("00000000-0000-0000-0000-000000000012"),
            checks: vec![MergeCheckDto {
                name: "fmt".into(),
                argv: vec!["true".into()],
            }],
        },
        Command::GetForge {
            project: project.clone(),
        },
        Command::SetForge {
            project: project.clone(),
            settings: ForgeSettingsDto {
                connection: None,
                repos: Vec::new(),
                import_label: None,
                pr_on_approve: true,
                comments_to_fix_tasks: true,
                merge: ForgeMergeOptionsDto {
                    require_ci_green: true,
                    delete_branch_after_merge: true,
                },
            },
        },
        Command::VerifyForge {
            project: project.clone(),
        },
        Command::DisconnectForge {
            project: project.clone(),
        },
        Command::SyncForgeNow {
            project: project.clone(),
        },
        Command::GetTaskReview {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::ApproveTask {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::AddTaskDecision {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            text: "x".into(),
        },
        Command::RemoveTaskDecision {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            number: 1,
        },
        Command::LinkTasks {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            other: TaskId::new("00000000-0000-0000-0000-000000000011"),
            kind: kas_protocol::TaskLinkKind::Needs,
            remove: false,
        },
        Command::EditTask {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            title: None,
            description: None,
        },
        Command::CancelTask {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            reason: None,
        },
        Command::ReopenTask {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
        },
        Command::SendBackTask {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
            comment: "please fix".into(),
        },
        Command::GetTaskTimeline {
            task: TaskId::new("00000000-0000-0000-0000-000000000010"),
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
            project: project.clone(),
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
        Command::Shutdown { force: false },
        Command::SetKeepRunning { keep_running: true },
        Command::GetPendingWork,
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
        Command::GetUpdateStatus,
        Command::CheckForUpdate,
        Command::ApplyUpdate {
            version: "1.2.0".into(),
            force: false,
        },
        Command::CancelUpdate,
        Command::SetUpdateSettings {
            settings: kas_protocol::UpdateSettings {
                check: true,
                install: kas_protocol::InstallMode::WhenIdle,
            },
        },
        Command::ExportProjects {
            projects: vec![project.clone()],
            options: kas_protocol::ArchiveOptions {
                include_history: false,
                include_index: false,
                include_attachments: false,
            },
            path: "/tmp/out.agentspace".into(),
        },
        Command::CancelExport,
        Command::InspectArchive {
            path: "/tmp/in.agentspace".into(),
        },
        Command::ImportArchive {
            path: "/tmp/in.agentspace".into(),
            choices: Vec::new(),
        },
        Command::ProjectMovePreflight {
            project: project.clone(),
        },
        Command::StartProjectMove {
            project: project.clone(),
            target: kas_protocol::MoveDevice {
                id: "vps".into(),
                name: "VPS".into(),
            },
            mode: kas_protocol::MoveMode::Move,
        },
        Command::GetProjectMove {
            project: project.clone(),
        },
        Command::CancelProjectMove {
            id: kas_protocol::MoveId::new("00000000-0000-7000-8000-000000000001"),
        },
        Command::FinishProjectMove {
            id: kas_protocol::MoveId::new("00000000-0000-7000-8000-000000000001"),
            target_project: project.clone(),
        },
        Command::ClearProjectMoved {
            project: project.clone(),
        },
        Command::ProjectMoveTargetCheck {
            remotes: Vec::new(),
            providers: Vec::new(),
            need_bytes: 0,
            format_version: kas_protocol::MOVE_FORMAT_VERSION,
        },
        Command::BeginMoveUpload {
            id: kas_protocol::MoveId::new("00000000-0000-7000-8000-000000000001"),
            name: "project.agentspace".into(),
            size: 1,
            sha256: "00".into(),
        },
        Command::FinishMoveUpload {
            upload: kas_protocol::UploadId::new("00000000-0000-7000-8000-000000000002"),
        },
        Command::ImportMovedProject {
            id: kas_protocol::MoveId::new("00000000-0000-7000-8000-000000000001"),
            mode: kas_protocol::MoveMode::Move,
            repos: Vec::new(),
        },
        Command::DiscardMovedProject {
            id: kas_protocol::MoveId::new("00000000-0000-7000-8000-000000000001"),
        },
        Command::ListLimits,
        Command::ListAccountUsage,
        Command::RefreshAccountUsage,
        Command::ResumeAgentNow {
            agent: agent.clone(),
        },
        Command::AddAttachment {
            project: project.clone(),
            name: "shot.png".into(),
            mime: Some("image/png".into()),
            data_base64: kas_protocol::SensitiveString::new("AAAA"),
        },
        Command::AddAttachmentFromPath {
            project: project.clone(),
            path: "shot.png".into(),
        },
        Command::GetAttachments {
            ids: vec![kas_protocol::AttachmentId::new("a1")],
        },
        Command::GetAttachmentContent {
            id: kas_protocol::AttachmentId::new("a1"),
        },
        Command::BeginUpload {
            project: project.clone(),
            name: "big.bin".into(),
            mime: None,
            size: 3,
            sha256: "0".repeat(64),
        },
        Command::UploadChunk {
            upload: kas_protocol::UploadId::new("u1"),
            offset: 0,
            data: kas_protocol::SensitiveString::new("AAAA"),
        },
        Command::FinishUpload {
            upload: kas_protocol::UploadId::new("u1"),
        },
        Command::CancelUpload {
            upload: kas_protocol::UploadId::new("u1"),
        },
        Command::BeginDownload {
            source: kas_protocol::DownloadSource::Attachment {
                id: kas_protocol::AttachmentId::new("a1"),
            },
        },
        Command::DownloadChunk {
            download: kas_protocol::DownloadId::new("d1"),
            offset: 0,
        },
        Command::FinishDownload {
            download: kas_protocol::DownloadId::new("d1"),
        },
        Command::MemoryStatus {
            project_id: project.clone(),
        },
        Command::SearchMemory {
            project_id: project.clone(),
            query: "q".into(),
            kinds: Vec::new(),
            limit: None,
        },
        Command::GetMemoryRecord {
            project_id: project.clone(),
            record_id: kas_protocol::MemoryRecordId::new("00000000-0000-0000-0000-000000000009"),
        },
        Command::RememberMemoryRecord {
            project_id: project.clone(),
            kind: kas_protocol::MemoryKind::Fact,
            title: "t".into(),
            body: "b".into(),
            tags: Vec::new(),
        },
        Command::SupersedeMemoryRecord {
            project_id: project.clone(),
            record_id: kas_protocol::MemoryRecordId::new("00000000-0000-0000-0000-000000000009"),
            body: "next".into(),
        },
        Command::RetireMemoryRecord {
            project_id: project.clone(),
            record_id: kas_protocol::MemoryRecordId::new("00000000-0000-0000-0000-000000000009"),
        },
        Command::SetSemanticSearch { enabled: false },
        Command::GetSemanticSearch,
        Command::GetNotifySettings,
        Command::SetNotifyEvent {
            kind: kas_protocol::NoticeKindDto::TaskDone,
            enabled: true,
        },
        Command::GetResources,
        Command::GetGitSetup,
        Command::InstallGit,
        Command::SetGitIdentity {
            name: "Dev".into(),
            email: "dev@example.com".into(),
        },
        Command::SetDeviceProfile {
            profile: Some(kas_protocol::DeviceProfile::Dedicated),
        },
        Command::SetFastIndexing { enabled: false },
        Command::SetLightLane { enabled: false },
        Command::UseAutomaticLimits,
        Command::GetSessionPolicy,
        Command::SetSessionPolicy {
            policy: kas_protocol::SessionPolicy {
                worker_idle_minutes: 10,
                coordinator_idle_minutes: 30,
                sleep_on_task_done: true,
                live_cap: kas_protocol::LiveCap::Auto,
            },
        },
        Command::GetSessionSlots,
        Command::GetStorage {
            project_id: project.clone(),
        },
        Command::SetBuildBudget { bytes: None },
        Command::CleanupStorage {
            project_id: project.clone(),
            request: kas_protocol::CleanupRequest::All(kas_protocol::CleanupAll::AllFree),
            confirmed: false,
        },
        Command::RescanStorage {
            project_id: project.clone(),
        },
        Command::DismissStorageRequest {
            project_id: project.clone(),
            item_id: "00000000-0000-0000-0000-000000000008".into(),
        },
    ]
    .into_iter()
    .chain(super::plan_samples::plan_commands(&project))
    .chain(super::rule_samples::rule_commands(&project))
    .chain(std::iter::once(Command::GetTaskContext {
        project_id: project.clone(),
        task_id: TaskId::new("00000000-0000-0000-0000-000000000004"),
        live: false,
    }))
    .chain(std::iter::once(Command::ListFeed {
        project: project.clone(),
        before: None,
        limit: None,
    }))
    .chain(std::iter::once(Command::ListReports {
        project: project.clone(),
        task: None,
        limit: None,
    }))
    .chain(std::iter::once(Command::GetAutonomy {
        project: project.clone(),
    }))
    .chain(std::iter::once(Command::SetAutonomyPolicy {
        project: project.clone(),
        policy: kas_protocol::AutonomyPolicy {
            mode: kas_protocol::AutonomyMode::Manual,
            max_consecutive_failures: 3,
            budget: kas_protocol::Budget {
                max_tokens: None,
                max_minutes: None,
            },
        },
    }))
    .chain(std::iter::once(Command::PauseAutonomy {
        project: project.clone(),
    }))
    .chain(std::iter::once(Command::ResumeAutonomy {
        project: project.clone(),
    }))
    .chain(secret_samples(&project))
    .chain(question_samples(&project))
    .chain(template_samples(&project))
    .chain(changeset_samples(&project))
    .chain(mcp_samples(&project))
    .chain(skill_samples(&project))
    .chain(usage_samples(&project))
    .chain(std::iter::once(Command::GetModelStats {
        project: Some(project.clone()),
        window: kas_protocol::StatsWindowDto::Last30Days,
    }))
    .chain(std::iter::once(Command::GetReviewerPolicy {
        project: project.clone(),
    }))
    .chain(std::iter::once(Command::SetReviewerPolicy {
        project: project.clone(),
        enabled: true,
        choice: None,
    }))
    .chain(std::iter::once(Command::ListTaskReviews {
        project: project.clone(),
        task: kas_protocol::TaskId::new("00000000-0000-0000-0000-000000000003"),
    }))
    .collect()
}

fn usage_samples(project: &WireProjectId) -> impl Iterator<Item = Command> {
    [
        Command::GetUsageSummary {
            project: Some(project.clone()),
            window: kas_protocol::UsageWindowDto::Today,
            group: kas_protocol::UsageGroupDto::Role,
        },
        Command::ListBudgets {
            project: Some(project.clone()),
        },
        Command::SaveBudget {
            input: kas_protocol::BudgetInputDto {
                id: None,
                scope: kas_protocol::BudgetScopeDto::Project {
                    project: project.clone(),
                },
                period: kas_protocol::BudgetPeriodDto::Day,
                max_tokens: 100,
            },
        },
        Command::DeleteBudget {
            id: kas_protocol::BudgetId::new("00000000-0000-0000-0000-00000000000b"),
        },
    ]
    .into_iter()
}

fn mcp_samples(project: &WireProjectId) -> impl Iterator<Item = Command> {
    let input = kas_protocol::McpServerWriteDto {
        name: "github".into(),
        transport: kas_protocol::McpTransportWriteDto::Stdio {
            command: "npx".into(),
            args: vec!["-y".into(), "mcp-github".into()],
            env: Vec::new(),
        },
        roles: kas_protocol::RoleFilterDto::All,
    };
    [
        Command::ListMcpServers {
            project: project.clone(),
        },
        Command::AddMcpServer {
            project: project.clone(),
            input: input.clone(),
        },
        Command::UpdateMcpServer {
            project: project.clone(),
            id: "github".into(),
            input,
        },
        Command::RemoveMcpServer {
            project: project.clone(),
            id: "github".into(),
        },
        Command::SetMcpServerEnabled {
            project: project.clone(),
            id: "github".into(),
            enabled: false,
        },
        Command::ListMcpCatalog,
        Command::ParseMcpJson {
            project: project.clone(),
            text: r#"{"mcpServers":{}}"#.into(),
        },
        Command::AddMcpServersFromJson {
            project: project.clone(),
            text: r#"{"mcpServers":{}}"#.into(),
            roles: kas_protocol::RoleFilterDto::All,
        },
    ]
    .into_iter()
}

fn skill_samples(project: &WireProjectId) -> impl Iterator<Item = Command> {
    let input = kas_protocol::SkillInputDto {
        name: "planning".into(),
        source: kas_protocol::SkillSourceDto::Folder {
            path: "/tmp/planning".into(),
        },
        roles: kas_protocol::RoleFilterDto::All,
    };
    [
        Command::ListSkills {
            project: project.clone(),
        },
        Command::AddSkill {
            project: project.clone(),
            input,
            global: false,
        },
        Command::RefreshSkill {
            project: project.clone(),
            name: "planning".into(),
        },
        Command::RemoveSkill {
            project: project.clone(),
            name: "planning".into(),
        },
        Command::SetSkillRoles {
            project: project.clone(),
            name: "planning".into(),
            roles: kas_protocol::RoleFilterDto::All,
        },
    ]
    .into_iter()
}

fn changeset_samples(project: &WireProjectId) -> impl Iterator<Item = Command> {
    let id = ChangesetId::new("00000000-0000-0000-0000-00000000000c");
    [
        Command::ListChangesets {
            project: project.clone(),
            open_only: true,
            limit: 10,
        },
        Command::GetChangeset {
            project: project.clone(),
            id: id.clone(),
        },
        Command::ProposeChanges {
            project: project.clone(),
            reason: "parity".into(),
            items: vec![ChangeKindDto::StartIndexing],
        },
        Command::ApproveChange {
            project: project.clone(),
            id: id.clone(),
            index: Some(0),
        },
        Command::RejectChange {
            project: project.clone(),
            id: id.clone(),
            index: None,
        },
        Command::RetryChange {
            project: project.clone(),
            id: id.clone(),
            index: 0,
        },
        Command::UndoChange {
            project: project.clone(),
            id: id.clone(),
            index: None,
        },
        Command::OnboardProject {
            project: project.clone(),
        },
        Command::GetOnboardingFindings {
            project: project.clone(),
            id,
        },
        Command::GetProjectSettings {
            project: project.clone(),
            section: None,
        },
    ]
    .into_iter()
}

fn template_samples(project: &WireProjectId) -> impl Iterator<Item = Command> {
    let template = "starter-rust-service".to_owned();
    [
        Command::ListTemplates,
        Command::GetTemplate {
            template: template.clone(),
        },
        Command::ImportTemplate {
            source: kas_protocol::TemplateSourceDto::File {
                path: "/tmp/team.kastemplate".into(),
            },
        },
        Command::ExportProjectTemplate {
            project: project.clone(),
            name: "n".into(),
            description: String::new(),
            path: "/tmp/out.kastemplate".into(),
        },
        Command::PreviewTemplate {
            template: template.clone(),
            project: project.clone(),
        },
        Command::ApplyTemplate {
            template: template.clone(),
            project: project.clone(),
        },
        Command::RemoveTemplate { template },
    ]
    .into_iter()
}

fn question_samples(project: &WireProjectId) -> impl Iterator<Item = Command> {
    let id = QuestionId::new("00000000-0000-0000-0000-00000000000b");
    [
        Command::ListQuestions {
            project: project.clone(),
            open_only: true,
            limit: 10,
        },
        Command::GetQuestion { id: id.clone() },
        Command::AnswerQuestion {
            id: id.clone(),
            answer: "yes".into(),
            chosen: None,
            save_as: None,
        },
        Command::EscalateQuestion {
            id: id.clone(),
            note: None,
        },
        Command::CancelQuestion { id },
    ]
    .into_iter()
}

fn secret_samples(project: &WireProjectId) -> impl Iterator<Item = Command> {
    let secret = SecretId::new("00000000-0000-0000-0000-000000000009");
    [
        Command::ListSecrets {
            project: project.clone(),
            repo: None,
            env: None,
        },
        Command::CreateSecret {
            project: project.clone(),
            name: "PARITY_TOKEN".into(),
            description: "parity sample".into(),
            scope: SecretScopeDto::Project,
            env: "staging".into(),
            value: SensitiveString::new("fake-parity-secret"),
            roles: None,
        },
        Command::UpdateSecret {
            secret: secret.clone(),
            description: None,
            value: None,
        },
        Command::DeleteSecret {
            secret: secret.clone(),
        },
        Command::ListSecretUses {
            project: project.clone(),
            limit: 10,
            secret: None,
            agent: None,
        },
        Command::SetSecretRoles {
            secret: secret.clone(),
            roles: kas_protocol::RoleFilterDto::All,
        },
        Command::RevealSecret {
            secret: secret.clone(),
        },
        Command::RotateSecret {
            secret: secret.clone(),
            value: SensitiveString::new("fake-parity-rotated"),
        },
        Command::AllowSecretOnce {
            project: project.clone(),
            agent: kas_protocol::AgentId::new("00000000-0000-0000-0000-00000000000b"),
            secret: secret.clone(),
        },
        Command::DenySecretGrant {
            project: project.clone(),
            secret: secret.clone(),
            agent: None,
        },
        Command::RestartCommands {
            project: project.clone(),
            runs: Vec::new(),
            secret: secret.clone(),
        },
    ]
    .into_iter()
}
