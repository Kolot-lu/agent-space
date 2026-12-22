//! Integration tests for the `kas` daemon.

mod archive_cli;
mod build_identity;
mod common;
mod compose_bind_safety;
mod coordinator_flow;
mod coordinator_mcp;
mod daemon_smoke;
mod isolation;
mod kas_exec;
mod mailbox_delivery;
mod mcp_streamable_session;
mod memory_compose;
mod model_settings_ws;
mod onboarding_e2e;
mod panic_cli;
mod pending_restore;
mod plan_compose;
mod project_identity_ws;
mod provider_setup_ws;
mod redaction_e2e;
mod remote_access;
mod review_corrections_ws;
mod reviewer_e2e;
mod skills_e2e;
mod tooling_e2e;
mod usage_e2e;
