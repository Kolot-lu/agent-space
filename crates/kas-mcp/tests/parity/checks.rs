//! Parity table completeness checks.

use super::classify::{Parity, classify, command_kind_name};
use super::samples::sample_commands;
use crate::common::fixture::fixture;
use crate::common::http::{post_ok, router_for, tool_names};
use crate::common::{INIT_BODY, LIST_BODY};
use kas_mcp::ToolsetKind;
use std::collections::{HashMap, HashSet};

#[test]
fn every_command_classified_exactly_once() {
    let samples = sample_commands();
    let mut seen = HashMap::new();
    for command in &samples {
        let name = command_kind_name(command);
        let parity = classify(command);
        assert!(
            seen.insert(name, parity).is_none(),
            "duplicate Command kind {name}"
        );
        if let Parity::UiOnly(reason) = parity {
            assert!(
                !reason.is_empty(),
                "{name} UI-only reason must be non-empty"
            );
        }
    }
    assert_eq!(
        seen.len(),
        samples.len(),
        "sample_commands must list each Command variant once"
    );
}

#[tokio::test]
async fn every_mapped_tool_is_in_coordinator_tools_list() {
    let fx = fixture("kas-mcp-parity-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let _ = post_ok(router.clone(), "tok", INIT_BODY).await;
    let listed = post_ok(router, "tok", LIST_BODY).await;
    let names = tool_names(&listed);
    let mut required = HashSet::new();
    for command in sample_commands() {
        if let Parity::Tool(tool) = classify(&command) {
            required.insert(tool);
        }
    }
    for tool in required {
        assert!(
            names.iter().any(|name| name == tool),
            "mapped tool `{tool}` missing from coordinator tools/list: {names:?}"
        );
    }
}
