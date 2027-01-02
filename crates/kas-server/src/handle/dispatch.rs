//! Command match dispatch for [`super::Handler`].

use super::Handler;
use kas_protocol::{Command, Outcome};

impl Handler {
    /// Runs one command and returns a success or failure outcome.
    #[allow(clippy::too_many_lines)]
    pub(crate) async fn handle(&self, command: Command) -> Outcome {
        if let Some(outcome) = self.handle_project_command(&command).await {
            return outcome;
        }
        if let Some(outcome) = self.handle_remote_command(&command).await {
            return outcome;
        }
        match command {
            Command::ListProjects
            | Command::CreateProject { .. }
            | Command::InspectFolder { .. }
            | Command::RescanProject { .. }
            | Command::SetProjectIsolation { .. }
            | Command::CreateFirstCommit { .. }
            | Command::SetRepoRoles { .. }
            | Command::SetRepoAccess { .. }
            | Command::ResetRepoAccess { .. }
            | Command::SetPrimaryRepo { .. }
            | Command::AddRepo { .. }
            | Command::RemoveRepo { .. }
            | Command::GetRepoStatus { .. }
            | Command::ListRepoFiles { .. }
            | Command::UpdateProject { .. }
            | Command::SetProjectIconImage { .. }
            | Command::GetProjectIcon { .. }
            | Command::UndoProjectIdentity { .. }
            | Command::SetProjectCoordinatorEdits { .. }
            | Command::DeleteProject { .. } => {
                unreachable!("project commands are handled above")
            }
            Command::ListPairedClients
            | Command::RevokeClient { .. }
            | Command::SetDevicePermission { .. }
            | Command::CreatePairingCode { .. }
            | Command::ListRemoteAudit { .. }
            | Command::BrowseDirs { .. }
            | Command::CloneRepo { .. }
            | Command::CreateDir { .. } => {
                unreachable!("remote commands are handled above")
            }
            Command::ListTasks { project } => self.list_tasks(project).await,
            Command::GetOverlaps { project_id } => self.get_overlaps(project_id).await,
            Command::ListPreviewServers { agent } => self.list_preview_servers(agent).await,
            Command::WatchPreview { agent, on } => self.watch_preview(agent, on).await,
            Command::CapturePreviewScreenshot {
                agent,
                port,
                path,
                width,
                height,
                wait_ms,
            } => {
                let request = kas_app::ScreenshotRequest {
                    port,
                    path,
                    width,
                    height,
                    wait_ms,
                };
                self.capture_preview_screenshot(agent, request).await
            }
            Command::ListPreviewScreenshots { agent, limit } => {
                self.list_preview_screenshots(agent, limit).await
            }
            Command::GetPreviewSettings => self.get_preview_settings().await,
            Command::SetPreviewSettings { browser_path } => {
                self.set_preview_settings(browser_path).await
            }
            Command::ListTemplates => self.list_templates().await,
            Command::GetTemplate { template } => self.get_template(template).await,
            Command::ImportTemplate { source } => self.import_template(source).await,
            Command::ExportProjectTemplate {
                project,
                name,
                description,
                path,
            } => {
                self.export_project_template(project, name, description, path)
                    .await
            }
            Command::PreviewTemplate { template, project } => {
                self.preview_template(template, project).await
            }
            Command::ApplyTemplate { template, project } => {
                self.apply_template(template, project).await
            }
            Command::RemoveTemplate { template } => self.remove_template(template).await,
            Command::GetNotifySettings => self.notify_settings(),
            Command::SetNotifyEvent { kind, enabled } => self.set_notify_event(kind, enabled).await,
            Command::GetMergeQueue { project } => self.get_merge_queue(project).await,
            Command::CancelMerge { task } => self.cancel_merge(task).await,
            Command::RetryMerge { entry } => self.retry_merge(entry).await,
            Command::SetMergeChecks {
                project,
                repo,
                checks,
            } => self.set_merge_checks(project, repo, checks).await,
            Command::GetForge { project } => self.get_forge(project).await,
            Command::SetForge { project, settings } => self.set_forge(project, settings).await,
            Command::VerifyForge { project } => self.verify_forge(project).await,
            Command::DisconnectForge { project } => self.disconnect_forge(project).await,
            Command::SyncForgeNow { project } => self.sync_forge_now(project).await,
            Command::GetTaskReview { task } => self.get_task_review(task).await,
            Command::ApproveTask { task } => self.approve_task(task).await,
            Command::SendBackTask { task, comment } => self.send_back_task(task, comment).await,
            Command::AddTaskDecision { task, text } => self.add_task_decision(task, text).await,
            Command::RemoveTaskDecision { task, number } => {
                self.remove_task_decision(task, number).await
            }
            Command::LinkTasks {
                task,
                other,
                kind,
                remove,
            } => self.link_tasks(task, other, kind, remove).await,
            Command::EditTask {
                task,
                title,
                description,
            } => self.edit_task(task, title, description).await,
            Command::CancelTask { task, reason } => self.cancel_task(task, reason).await,
            Command::ReopenTask { task } => self.reopen_task(task).await,
            Command::GetTaskTimeline { task } => self.get_task_timeline(task).await,
            Command::ListCheckpoints { task } => self.list_checkpoints(task).await,
            Command::CreateCheckpoint { task, label } => self.create_checkpoint(task, label).await,
            Command::CheckpointDiff { task, number } => self.checkpoint_diff(task, number).await,
            Command::RollbackCheckpoint { task, number } => {
                self.rollback_checkpoint(task, number).await
            }
            Command::ListAgents {
                project,
                include_removed,
            } => self.list_agents(project, include_removed).await,
            Command::SpawnAgent { project, agent } => self.spawn_agent(project, agent).await,
            Command::SendInput {
                agent,
                text,
                attachments,
            } => self.send_input(agent, text, attachments).await,
            Command::PauseAgent { agent } => self.pause_agent(agent).await,
            Command::ResumeAgent { agent } => self.resume_agent(agent).await,
            Command::StopAgent { agent } => self.stop_agent(agent).await,
            Command::RemoveAgent { agent, confirm } => self.remove_agent(agent, confirm).await,
            Command::SleepAgent { agent } => self.sleep_agent(agent).await,
            Command::WakeAgent { agent } => self.wake_agent(agent).await,
            Command::StartQueuedNow { agent } => self.start_queued_now(agent).await,
            Command::ListQueuedPrompts { agent } => self.list_queued_prompts(agent).await,
            Command::UpdateQueuedPrompt { prompt, text } => {
                self.update_queued_prompt(prompt, text).await
            }
            Command::RemoveQueuedPrompt { prompt } => self.remove_queued_prompt(prompt).await,
            Command::ClearPromptQueue { agent } => self.clear_prompt_queue(agent).await,
            Command::SendQueuedNow { agent } => self.send_queued_now(agent).await,
            Command::AnswerPermission { request, option_id } => {
                self.answer_permission(request, option_id).await
            }
            Command::SetPermissionMode { agent, mode } => {
                self.set_permission_mode(agent, mode).await
            }
            Command::SetAgentModel {
                agent,
                model,
                reasoning_effort,
            } => self.set_agent_model(agent, model, reasoning_effort).await,
            Command::TailEvents {
                agent,
                after_seq,
                limit,
            } => self.tail_events(agent, after_seq, limit).await,
            Command::SendToCoordinator {
                project,
                text,
                permission_mode,
            } => {
                self.send_to_coordinator(project, text, permission_mode)
                    .await
            }
            Command::ListMessages { project, limit } => self.list_messages(project, limit).await,
            Command::ListPendingPermissions { project } => {
                self.list_pending_permissions(project).await
            }
            Command::Doctor => self.doctor().await,
            Command::ListProviders => self.list_providers(),
            Command::ListModels { provider } => self.list_models(provider).await,
            Command::RefreshModels { provider } => self.refresh_models(provider).await,
            Command::GetModelSettings { project } => self.get_model_settings(project).await,
            Command::SetGlobalModels { defaults } => self.set_global_models(defaults).await,
            Command::SetProjectModels { project, defaults } => {
                self.set_project_models(project, defaults).await
            }
            Command::SetRoleModel {
                project,
                role,
                model,
            } => self.set_role_model(project, role, model).await,
            Command::ResolveModel {
                project,
                role,
                kind,
            } => self.resolve_model(project, role, kind).await,
            Command::ProviderStatuses => self.provider_statuses().await,
            Command::ProviderStatus { provider } => self.provider_status(provider).await,
            Command::ProviderUseBinary { provider, path } => {
                self.provider_use_binary(provider, path).await
            }
            Command::ProviderSetApiKey { provider, key } => {
                self.provider_set_api_key(provider, key.as_str()).await
            }
            Command::ProviderClearApiKey { provider } => {
                self.provider_clear_api_key(provider).await
            }
            Command::ProviderInstall { provider } => self.provider_install(provider).await,
            Command::ProviderCancelInstall { provider } => {
                self.provider_cancel_install(provider).await
            }
            Command::ProviderUpdate { provider } => self.provider_update(provider).await,
            Command::ProviderRemove { provider } => self.provider_remove(provider).await,
            Command::ProviderSignIn { provider } => self.provider_sign_in(provider).await,
            Command::ProviderSignInReopen { provider } => {
                self.provider_sign_in_reopen(provider).await
            }
            Command::ProviderSignInCancel { provider } => {
                self.provider_sign_in_cancel(provider).await
            }
            Command::ProviderSignOut { provider } => self.provider_sign_out(provider).await,
            Command::ProviderSignOutEverywhere { provider } => {
                self.provider_sign_out_everywhere(provider).await
            }
            Command::Shutdown { force } => self.shutdown(force).await,
            Command::SetKeepRunning { keep_running } => self.set_keep_running(keep_running),
            Command::GetPendingWork => self.get_pending_work().await,
            Command::ListCommands {
                ref project,
                ref agent,
                include_finished,
            } => {
                self.list_commands(project.as_ref(), agent.as_ref(), include_finished)
                    .await
            }
            Command::GetCommandOutput { ref id, tail } => self.get_command_output(id, tail),
            Command::KillCommand { ref id, reason } => self.kill_command(id, reason).await,
            Command::CancelCommand { ref id } => self.cancel_command(id),
            Command::MoveCommandToFront { ref id } => self.move_command_to_front(id),
            Command::SetCommandLimits { ref limits } => self.set_command_limits(limits).await,
            Command::GetSystemLoad => self.get_system_load(),
            Command::GetPanicPreview => self.get_panic_preview().await,
            Command::Panic => self.panic_all().await,
            Command::ListBackups => self.list_backups().await,
            Command::CreateBackup => self.create_backup().await,
            Command::RestoreBackup { name } => self.restore_backup(name).await,
            Command::SetBackupKeepDaily { keep } => self.set_backup_keep_daily(keep).await,
            Command::GetUpdateStatus => self.get_update_status(),
            Command::CheckForUpdate => self.check_for_update().await,
            Command::ApplyUpdate { version, force } => self.apply_update(version, force).await,
            Command::CancelUpdate => self.cancel_update().await,
            Command::SetUpdateSettings { settings } => self.set_update_settings(settings).await,
            Command::ExportProjects {
                projects,
                options,
                path,
            } => self.export_projects(projects, options, path).await,
            Command::CancelExport => self.cancel_export(),
            Command::InspectArchive { path } => self.inspect_archive(path).await,
            Command::ImportArchive { path, choices } => self.import_archive(path, choices).await,
            Command::ProjectMovePreflight { .. } => {
                self.project_move_not_ready("ProjectMovePreflight")
            }
            Command::StartProjectMove { .. } => self.project_move_not_ready("StartProjectMove"),
            Command::GetProjectMove { .. } => self.project_move_not_ready("GetProjectMove"),
            Command::CancelProjectMove { .. } => self.project_move_not_ready("CancelProjectMove"),
            Command::FinishProjectMove { .. } => self.project_move_not_ready("FinishProjectMove"),
            Command::ClearProjectMoved { .. } => self.project_move_not_ready("ClearProjectMoved"),
            Command::ProjectMoveTargetCheck { .. } => {
                self.project_move_not_ready("ProjectMoveTargetCheck")
            }
            Command::BeginMoveUpload { .. } => self.project_move_not_ready("BeginMoveUpload"),
            Command::FinishMoveUpload { .. } => self.project_move_not_ready("FinishMoveUpload"),
            Command::ImportMovedProject { .. } => self.project_move_not_ready("ImportMovedProject"),
            Command::DiscardMovedProject { .. } => {
                self.project_move_not_ready("DiscardMovedProject")
            }
            Command::ListLimits => self.list_limits().await,
            Command::ListAccountUsage => self.list_account_usage().await,
            Command::RefreshAccountUsage => self.refresh_account_usage(),
            Command::ResumeAgentNow { agent } => self.resume_agent_now(agent).await,
            Command::AddAttachment {
                project,
                name,
                mime,
                data_base64,
            } => self.add_attachment(project, name, mime, data_base64).await,
            Command::AddAttachmentFromPath { project, path } => {
                self.add_attachment_from_path(project, path).await
            }
            Command::GetAttachments { ids } => self.get_attachments(ids).await,
            Command::GetAttachmentContent { id } => self.get_attachment_content(id).await,
            Command::BeginUpload {
                project,
                name,
                mime,
                size,
                sha256,
            } => self.begin_upload(project, name, mime, size, sha256).await,
            Command::UploadChunk {
                upload,
                offset,
                data,
            } => self.upload_chunk(upload, offset, data).await,
            Command::FinishUpload { upload } => self.finish_upload(upload).await,
            Command::CancelUpload { upload } => self.cancel_upload(upload).await,
            Command::BeginDownload { source } => self.begin_download(source).await,
            Command::DownloadChunk { download, offset } => {
                self.download_chunk(download, offset).await
            }
            Command::FinishDownload { download } => self.finish_download(download).await,
            Command::MemoryStatus { project_id } => self.memory_status(project_id).await,
            Command::SearchMemory {
                project_id,
                query,
                kinds,
                limit,
            } => self.search_memory(project_id, query, kinds, limit).await,
            Command::GetMemoryRecord {
                project_id,
                record_id,
            } => self.get_memory_record(project_id, record_id).await,
            Command::RememberMemoryRecord {
                project_id,
                kind,
                title,
                body,
                tags,
            } => {
                self.remember_memory_record(project_id, kind, title, body, tags)
                    .await
            }
            Command::SupersedeMemoryRecord {
                project_id,
                record_id,
                body,
            } => {
                self.supersede_memory_record(project_id, record_id, body)
                    .await
            }
            Command::RetireMemoryRecord {
                project_id,
                record_id,
            } => self.retire_memory_record(project_id, record_id).await,
            Command::SetSemanticSearch { enabled } => self.set_semantic_search(enabled).await,
            Command::GetSemanticSearch => self.get_semantic_search().await,
            Command::GetResources => self.get_resources(),
            Command::GetGitSetup => self.get_git_setup().await,
            Command::InstallGit => self.install_git().await,
            Command::SetGitIdentity { name, email } => self.set_git_identity(name, email).await,
            Command::SetDeviceProfile { profile } => self.set_device_profile(profile).await,
            Command::SetFastIndexing { enabled } => self.set_fast_indexing(enabled).await,
            Command::SetLightLane { enabled } => self.set_light_lane(enabled).await,
            Command::UseAutomaticLimits => self.use_automatic_limits().await,
            Command::GetSessionPolicy => self.get_session_policy(),
            Command::SetSessionPolicy { policy } => self.set_session_policy(policy).await,
            Command::GetSessionSlots => self.get_session_slots().await,
            Command::GetStorage { project_id } => self.get_storage(project_id).await,
            Command::SetBuildBudget { bytes } => self.set_build_budget(bytes).await,
            Command::CleanupStorage {
                project_id,
                request,
                confirmed,
            } => self.cleanup_storage(project_id, request, confirmed).await,
            Command::RescanStorage { project_id } => self.rescan_storage(project_id).await,
            Command::DismissStorageRequest {
                project_id,
                item_id,
            } => self.dismiss_storage_request(project_id, item_id).await,
            Command::GetPlanOverview { project_id, depth } => {
                self.get_plan_overview(project_id, depth).await
            }
            Command::GetPlanNode {
                project_id,
                node_id,
            } => self.get_plan_node(project_id, node_id).await,
            Command::GetPlanPhase {
                project_id,
                phase_id,
            } => self.get_plan_phase(project_id, phase_id).await,
            Command::GetPlanProgress { project_id } => self.get_plan_progress(project_id).await,
            Command::GetPlanLayout {
                project_id,
                collapsed,
            } => self.get_plan_layout(project_id, collapsed).await,
            Command::UpsertPlanNode {
                project_id,
                node_id,
                input,
            } => self.upsert_plan_node(project_id, node_id, input).await,
            Command::DeletePlanNode {
                project_id,
                node_id,
                cascade,
            } => self.delete_plan_node(project_id, node_id, cascade).await,
            Command::LinkPlanNodes { project_id, edge } => {
                self.link_plan_nodes(project_id, edge).await
            }
            Command::UnlinkPlanNodes { project_id, edge } => {
                self.unlink_plan_nodes(project_id, edge).await
            }
            Command::UpsertPlanPhase {
                project_id,
                phase_id,
                input,
            } => self.upsert_plan_phase(project_id, phase_id, input).await,
            Command::DeletePlanPhase {
                project_id,
                phase_id,
                reassign_to,
            } => {
                self.delete_plan_phase(project_id, phase_id, reassign_to)
                    .await
            }
            Command::SetTaskPlan {
                project_id,
                task_id,
                phase_id,
                node_ids,
                estimate,
            } => {
                self.set_task_plan(project_id, task_id, phase_id, node_ids, estimate)
                    .await
            }
            Command::ListRules {
                project_id,
                statuses,
                tag,
                scope,
            } => self.list_rules(project_id, statuses, tag, scope).await,
            Command::GetRule {
                project_id,
                rule_id,
            } => self.get_rule(project_id, rule_id).await,
            Command::AddRule { project_id, input } => self.add_rule(project_id, input).await,
            Command::ApproveRule {
                project_id,
                rule_id,
                edit,
            } => self.approve_rule(project_id, rule_id, edit).await,
            Command::RejectRule {
                project_id,
                rule_id,
                reason,
            } => self.reject_rule(project_id, rule_id, reason).await,
            Command::RestoreRule {
                project_id,
                rule_id,
            } => self.restore_rule(project_id, rule_id).await,
            Command::UndoRuleBatch {
                project_id,
                batch_id,
            } => self.undo_rule_batch(project_id, batch_id).await,
            Command::GetLastRuleBatch { project_id } => self.last_rule_batch(project_id).await,
            Command::EditRule {
                project_id,
                rule_id,
                input,
            } => self.edit_rule(project_id, rule_id, input).await,
            Command::RetireRule {
                project_id,
                rule_id,
                reason,
            } => self.retire_rule(project_id, rule_id, reason).await,
            Command::ConfirmRule {
                project_id,
                rule_id,
            } => self.confirm_rule(project_id, rule_id).await,
            Command::ListStaleRules { project_id } => self.list_stale_rules(project_id).await,
            Command::ListRuleConflicts { project_id } => self.list_rule_conflicts(project_id).await,
            Command::CheckRule {
                project_id,
                input,
                exclude,
            } => self.check_rule(project_id, input, exclude).await,
            Command::ListRuleImportSources { project_id } => {
                self.list_rule_import_sources(project_id).await
            }
            Command::PreviewRuleImport { project_id, path } => {
                self.preview_rule_import(project_id, path).await
            }
            Command::ImportRules { project_id, rules } => {
                self.import_rules(project_id, rules).await
            }
            Command::ExportRules { project_id, format } => {
                self.export_rules(project_id, format).await
            }
            Command::SetRuleChecks {
                project_id,
                rule_id,
                checks,
            } => self.set_rule_checks(project_id, rule_id, checks).await,
            Command::GetTaskContext {
                project_id,
                task_id,
                live,
            } => self.get_task_context(project_id, task_id, live).await,
            Command::ListFeed {
                project,
                before,
                limit,
            } => self.list_feed(project, before, limit).await,
            Command::ListReports {
                project,
                task,
                limit,
            } => self.list_reports(project, task, limit).await,
            Command::GetAutonomy { project } => self.get_autonomy(project).await,
            Command::SetAutonomyPolicy { project, policy } => {
                self.set_autonomy_policy(project, policy).await
            }
            Command::PauseAutonomy { project } => self.pause_autonomy(project).await,
            Command::ResumeAutonomy { project } => self.resume_autonomy(project).await,
            Command::ListSecrets { project, repo, env } => {
                self.list_secrets(project, repo, env).await
            }
            Command::CreateSecret {
                project,
                name,
                description,
                scope,
                env,
                value,
                roles,
            } => {
                self.create_secret(super::secrets::CreateSecretCall {
                    project,
                    name,
                    description,
                    scope,
                    env,
                    value,
                    roles,
                })
                .await
            }
            Command::UpdateSecret {
                secret,
                description,
                value,
            } => self.update_secret(secret, description, value).await,
            Command::DeleteSecret { secret } => self.delete_secret(secret).await,
            Command::ListSecretUses {
                project,
                limit,
                secret,
                agent,
            } => self.list_secret_uses(project, limit, secret, agent).await,
            Command::SetSecretRoles { secret, roles } => self.set_secret_roles(secret, roles).await,
            Command::RevealSecret { secret } => self.reveal_secret(secret).await,
            Command::RotateSecret { secret, value } => self.rotate_secret(secret, value).await,
            Command::AllowSecretOnce {
                project,
                agent,
                secret,
            } => self.allow_secret_once(project, agent, secret).await,
            Command::DenySecretGrant {
                project,
                secret,
                agent,
            } => self.deny_secret_grant(project, secret, agent).await,
            Command::RestartCommands {
                project,
                runs,
                secret,
            } => self.restart_commands(project, runs, secret).await,
            Command::ListQuestions {
                project,
                open_only,
                limit,
            } => self.list_questions(project, open_only, limit).await,
            Command::GetQuestion { id } => self.get_question(id).await,
            Command::AnswerQuestion {
                id,
                answer,
                chosen,
                save_as,
            } => self.answer_question(id, answer, chosen, save_as).await,
            Command::EscalateQuestion { id, note } => self.escalate_question(id, note).await,
            Command::CancelQuestion { id } => self.cancel_question(id).await,
            Command::ListChangesets {
                project,
                open_only,
                limit,
            } => self.list_changesets(project, open_only, limit).await,
            Command::GetChangeset { project, id } => self.get_changeset(project, id).await,
            Command::ProposeChanges {
                project,
                reason,
                items,
            } => self.propose_changes(project, reason, items).await,
            Command::ApproveChange { project, id, index } => {
                self.approve_change(project, id, index).await
            }
            Command::RejectChange { project, id, index } => {
                self.reject_change(project, id, index).await
            }
            Command::RetryChange { project, id, index } => {
                self.retry_change(project, id, index).await
            }
            Command::UndoChange { project, id, index } => {
                self.undo_change(project, id, index).await
            }
            Command::OnboardProject { project } => self.onboard_project(project).await,
            Command::GetOnboardingStatus { project } => self.get_onboarding_status(project).await,
            Command::GetOnboardingFindings { project, id } => {
                self.get_onboarding_findings(project, id).await
            }
            Command::GetProjectSettings { project, section } => {
                self.get_project_settings(project, section).await
            }
            Command::ListMcpServers { project } => self.list_mcp_servers(project).await,
            Command::AddMcpServer { project, input } => self.add_mcp_server(project, input).await,
            Command::UpdateMcpServer { project, id, input } => {
                self.update_mcp_server(project, id, input).await
            }
            Command::RemoveMcpServer { project, id } => self.remove_mcp_server(project, id).await,
            Command::SetMcpServerEnabled {
                project,
                id,
                enabled,
            } => self.set_mcp_server_enabled(project, id, enabled).await,
            Command::ListMcpCatalog => self.list_mcp_catalog(),
            Command::ParseMcpJson { project, text } => self.parse_mcp_json(project, text).await,
            Command::AddMcpServersFromJson {
                project,
                text,
                roles,
            } => self.add_mcp_servers_from_json(project, text, roles).await,
            Command::ListSkills { project } => self.list_skills(project).await,
            Command::AddSkill {
                project,
                input,
                global,
            } => self.add_skill(project, input, global).await,
            Command::RefreshSkill { project, name } => self.refresh_skill(project, name).await,
            Command::RemoveSkill { project, name } => self.remove_skill(project, name).await,
            Command::SetSkillRoles {
                project,
                name,
                roles,
            } => self.set_skill_roles(project, name, roles).await,
            Command::GetUsageSummary {
                project,
                window,
                group,
            } => self.get_usage_summary(project, window, group).await,
            Command::ListBudgets { project } => self.list_budgets(project).await,
            Command::SaveBudget { input } => self.save_budget(input).await,
            Command::DeleteBudget { id } => self.delete_budget(id).await,
            Command::GetModelStats { project, window } => {
                self.get_model_stats(project, window).await
            }
            Command::GetReviewerPolicy { project } => self.get_reviewer_policy(project).await,
            Command::SetReviewerPolicy {
                project,
                enabled,
                choice,
            } => self.set_reviewer_policy(project, enabled, choice).await,
            Command::ListTaskReviews { project, task } => {
                self.list_task_reviews(project, task).await
            }
        }
    }
}
