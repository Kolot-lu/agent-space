//! Every `/ui` [`Command`] maps to a coordinator MCP tool or an explicit UI-only reason.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "parity/checks.rs"]
mod checks;
#[path = "parity/classify.rs"]
mod classify;
#[path = "parity/plan_samples.rs"]
mod plan_samples;
#[path = "parity/rule_samples.rs"]
mod rule_samples;
#[path = "parity/samples.rs"]
mod samples;
