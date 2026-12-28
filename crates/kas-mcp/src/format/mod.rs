//! Short text formatting for MCP tool results.

mod activity;
mod agent;
mod attachment;
mod commands;
mod events;
mod memory;
mod models;
mod plan;
mod plan_labels;
mod result;
mod rules;
mod storage;
mod summary;
mod task_list;

#[cfg(test)]
mod tests;

pub(crate) use activity::{format_agent_activity, rfc3339};
pub(crate) use agent::{SessionNote, format_agent, format_agent_with_limits, format_held_mail};
pub(crate) use attachment::{format_attachment, format_unpacked};
pub(crate) use commands::{
    format_command_progress, format_command_run, format_command_status_line, format_system_load,
};
pub(crate) use events::format_agent_event;
pub(crate) use memory::{
    OVERVIEW_CODE_MAP_BUDGET, format_code_map, format_memory_record, format_module_summary,
    format_project_memory_overview, format_search_results, format_summary_pending,
};
pub(crate) use models::{format_model_catalog, format_model_settings, format_provider};
pub(crate) use plan::{
    format_phase, format_plan_node, format_plan_overview, format_progress, format_task_plan,
};
pub(crate) use rules::{
    format_proposal_summary, format_propose_answer, format_rule_proposals_page, format_rules,
    format_stale_rules, parse_rule_source, rule_title,
};

pub(crate) use result::{
    app_err, bad_args, map_app_list, map_app_result, text_err, text_lines_or_empty, text_ok,
};
pub(crate) use storage::{
    format_cleanup_outcome, format_released, format_repo_sync, format_storage_report,
};
pub(crate) use summary::{
    format_icon, format_message, format_message_full, format_message_page, format_permission,
    format_project_overview, format_task,
};
pub(crate) use task_list::{format_task_card, format_task_line, short_task_ids};

/// MCP text form of a mailbox sender: `agent:<id>`, `user` or `system`.
pub(crate) fn format_sender(sender: &kas_domain::Sender) -> String {
    match sender {
        kas_domain::Sender::Agent { id } => format!("agent:{id}"),
        kas_domain::Sender::User => "user".into(),
        kas_domain::Sender::System => "system".into(),
    }
}
