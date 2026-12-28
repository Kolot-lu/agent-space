//! Shared helpers for the `kas-daemon` integration tests.
//!
//! Not every test binary uses every helper; that is expected for a shared support module.
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod flow;
mod flow_finish;
mod kas_bin;
mod lists;
mod mcp;
mod onboard;
mod onboard_env;
mod script;
mod seen;
mod server;
mod ui;

pub(crate) use flow::{
    assert_workers_see_own_tasks, exchange_contract_while_busy, plan_spawn_and_capture_tokens,
    start_coordinator,
};
pub(crate) use flow_finish::{
    answer_worker_permission, assert_worker_negatives, complete_and_assert_review,
};
pub(crate) use kas_bin::test_kas;
pub(crate) use lists::{agent_named, list_agents, list_pending_permissions, list_tasks};
pub(crate) use mcp::{
    await_event, call_tool, call_tool_ok, field_after, initialize_session,
    insert_coordinator_token, insert_mcp_token, list_tools, tool_text,
};
pub(crate) use onboard::{
    Boot, SECRETS, assert_no_secrets_stored, assert_note, assert_scan, boot, boot_with, has_import,
    load_sheet, play_coordinator, wait_auto_run,
};
pub(crate) use onboard_env::{
    ENV_SECRETS, assert_env_files_listed, onboard_now, plant_env_files, stored_secrets,
};
pub(crate) use script::{
    ack_marker_updates, echo_mcp_token_updates, permission_turn, write_coordinator_mcp_script,
    write_empty_fake_script, write_flow_script, write_script,
};
pub(crate) use seen::{SeenUi, plant_onboard_fixture, sqlite_omits, text_omits};
pub(crate) use server::{
    CoordinatorRelay, RelayServer, compose, compose_demo_project, compose_options,
    compose_options_with_script, compose_serve_with_deps, connect_coordinator_relay, connect_relay,
    create_project, fake_binary, hello_and_welcome, make_git_dir, relay_agent, serve_composed,
    spawn_router, start_relay_server, start_relay_with,
};
pub(crate) use ui::{
    assert_marker_absent, assert_marker_delivered, await_response, await_response_seen,
    echo_mcp_token, is_pending, request_output, request_output_seen, send_and_capture_echo,
    send_input_done, wait_permission_saved, wait_turn_cancelled,
};
