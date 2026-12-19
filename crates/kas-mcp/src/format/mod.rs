//! Short text formatting for MCP tool results.

mod agent;
mod attachment;
mod commands;
mod events;
mod models;
mod result;
mod summary;

#[cfg(test)]
mod tests;

pub(crate) use agent::{format_agent, format_agent_with_limits};
pub(crate) use attachment::format_attachment;
pub(crate) use commands::{
    format_command_progress, format_command_run, format_command_status_line, format_system_load,
};
pub(crate) use events::format_agent_event;
pub(crate) use models::{format_model_catalog, format_model_settings, format_provider};

pub(crate) use result::{
    app_err, bad_args, map_app_list, map_app_result, text_err, text_lines_or_empty, text_ok,
};
pub(crate) use summary::{
    format_icon, format_message, format_permission, format_project_overview, format_task,
};
