//! Domain / app ↔ protocol DTO mapping (only place this conversion is allowed).

mod account_usage;
mod agent;
mod archive;
mod attachment;
mod autonomy;
mod backup;
mod base64;
mod changesets;
mod checkpoint;
mod command;
mod context;
mod doctor;
mod error;
mod event;
mod files;
mod forge;
mod git_setup;
mod identity;
mod ids;
mod limit;
mod memory;
mod memory_records;
mod merge_queue;
mod message;
mod notify;
mod overlap;
mod permission;
mod plan;
mod preview;
mod project;
mod provider_setup;
mod questions;
mod remote;
mod report;
mod resources;
mod review;
mod reviewer;
mod rules;
mod rules_import;
mod secrets;
mod sessions;
mod settings;
mod stats;
mod storage;
mod task;
mod templates;
mod time;
mod timeline;
mod tooling;
mod transfer;
mod update;
mod usage;

pub(crate) use account_usage::account_usage;
pub(crate) use agent::{
    agent, agent_removal, model_choice, model_choice_in, permission_mode_in, spawn_fields,
};
pub(crate) use archive::{
    archive_choices_in, archive_options_in, archive_preview, export_report, import_report,
};
pub(crate) use attachment::attachment;
pub(crate) use autonomy::{autonomy, policy_in};
pub(crate) use backup::{backup_info, backup_list, restore_outcome};
pub(crate) use base64::{decode as decode_base64, encode as encode_base64};
pub(crate) use changesets::{
    changeset, findings, kinds_in, onboarding_run, parse_changeset_id, section_in, settings_view,
};
pub(crate) use checkpoint::{checkpoint, rollback_outcome, task_checkpoints};
pub(crate) use command::{command_limits_in, command_run, system_load_snapshot};
pub(crate) use context::{live_view, snapshot_view};
pub(crate) use doctor::doctor_report;
pub(crate) use error::api_error;
pub(crate) use event::{agent_event, event};
pub(crate) use files::file_changes;
pub(crate) use forge::{forge_account, forge_link, forge_view, settings_in};
pub(crate) use git_setup::git_setup;
pub(crate) use identity::{pending_work, started_by};
pub(crate) use ids::{
    agent_id_out, parse_agent_id, parse_attachment_id, parse_command_id, parse_feed_entry_id,
    parse_memory_record_id, parse_merge_entry_id, parse_permission_request_id, parse_project_id,
    parse_queued_prompt_id, parse_repo_id, parse_task_id, project_id_out,
};
pub(crate) use limit::limit_state;
pub(crate) use memory::{memory_status, semantic_search_status};
pub(crate) use memory_records::{
    memory_kind_in, memory_record_view, memory_search, search_kind_in,
};
pub(crate) use merge_queue::{merge_check_in, merge_entry};
pub(crate) use message::message;
pub(crate) use notify::{notice, notice_kind_from_wire, notify_events};
pub(crate) use overlap::overlap;
pub(crate) use permission::permission_request;
pub(crate) use plan::{
    node_detail, node_input_in, parse_phase_id, parse_plan_node_id, phase_detail, phase_input_in,
    plan_deleted, plan_edge_in, plan_layout, plan_node, plan_overview, plan_phase, progress_report,
    task_plan_in,
};
pub(crate) use preview::preview_server;
pub(crate) use project::{
    folder_scan, isolation_mode_in, project, project_icon_in, project_repo, repo_access_in,
    repo_access_out,
};
pub(crate) use provider_setup::{install_progress, provider_setup_status};
pub(crate) use questions::{parse_question_id, question, save_as_in};
pub(crate) use remote::{
    audit_entry, paired_client, pairing_code, parse_client_key, permission_from_wire,
    permission_to_wire, unauthorized,
};
pub(crate) use report::{feed_entry, report};
pub(crate) use resources::{device_profile_in, resource_view};
pub(crate) use review::{approve_outcome, task_review};
pub(crate) use reviewer::{reviewer_policy, reviewer_policy_in, task_review_record};
pub(crate) use rules::{
    rule_batch, rule_checks_in, rule_filter_in, rule_history, rule_input_in, rule_issue, rule_pair,
    rule_view, stale_rule,
};
pub(crate) use rules_import::{
    rule_export_file, rule_format_in, rule_import_preview, rule_import_source,
};
pub(crate) use secrets::{create_in, opt_env, secret, secret_id, secret_use, update_in};
pub(crate) use sessions::{
    prompt_delivery, queued_prompt, session_policy, session_policy_in, session_slots,
};
pub(crate) use settings::{
    model_defaults_in, model_settings, models_output, provider_info, role_name_in,
};
pub(crate) use stats::{model_stats, stats_window_in};
pub(crate) use storage::{
    build_output, cleanup_outcome, cleanup_request_in, storage_disk, storage_item_id_in,
    storage_report,
};
pub(crate) use task::{task, task_link_kind};
pub(crate) use templates::{apply_report, preview, template, template_source, template_summary};
pub(crate) use timeline::task_timeline;
pub(crate) use tooling::{
    catalog_entry, parse_preview, roles_in, roles_only, server_name_in, server_view,
    skill_input_in, skill_name_in, skill_view, write_in,
};
pub(crate) use transfer::{download, download_source, parse_download_id, parse_upload_id, upload};
pub(crate) use update::{update_phase, update_settings, update_settings_in, update_status};
pub(crate) use usage::{
    budget_input_in, budget_status, group_in, parse_budget_id, token_budget, usage_summary,
    window_in,
};
