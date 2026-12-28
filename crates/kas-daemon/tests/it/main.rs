//! Integration tests for the `kas` daemon.

mod archive_cli;
mod archive_import;
mod build_identity;
mod common;
mod compose_bind_safety;
mod coordinator_flow;
mod coordinator_mcp;
mod daemon_smoke;
mod devices_cli;
mod forge_compose;
mod isolation;
mod kas_exec;
mod keychain_start;
mod mailbox_delivery;
mod mcp_streamable_session;
mod memory_compose;
mod model_settings_ws;
mod onboarding_e2e;
mod panic_cli;
mod pause_permission;
mod pending_restore;
mod plan_compose;
mod project_identity_ws;
mod provider_cli;
mod provider_setup_ws;
mod redaction_e2e;
mod remote_access;
mod remote_forward;
mod remote_iroh;
mod remote_sidecar;
mod review_corrections_ws;
mod reviewer_e2e;
mod secrets_backend_cli;
mod service_cli;
mod service_install_script;
mod skills_e2e;
mod state_block_e2e;
mod stop_cli;
mod templates_e2e;
mod tooling_e2e;
mod transfer_e2e;
// These build a `.tar.gz` holding a shell script and run it; the Windows path (zip, `kas.exe`) is
// covered end to end by QA.
#[cfg(unix)]
mod update;
mod usage_e2e;
