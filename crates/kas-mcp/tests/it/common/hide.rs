//! Shared MCP isolation assertions: a foreign id must look missing.

use super::http::call_coord_tool;

pub(crate) const MISSING: &str = "00000000-0000-0000-0000-000000000099";

pub(crate) fn assert_hidden(foreign: &str, missing: &str, foreign_id: &str, missing_id: &str) {
    assert!(foreign.contains("not found"), "{foreign}");
    assert_eq!(
        foreign.replace(foreign_id, "id"),
        missing.replace(missing_id, "id"),
    );
}

pub(crate) async fn hide(
    fx: &super::fixture::Fixture,
    tool: &str,
    foreign_args: &str,
    missing_args: &str,
    foreign_id: &str,
) {
    hide_named(fx, tool, foreign_args, missing_args, foreign_id, MISSING).await;
}

pub(crate) async fn hide_named(
    fx: &super::fixture::Fixture,
    tool: &str,
    foreign_args: &str,
    missing_args: &str,
    foreign_id: &str,
    missing_id: &str,
) {
    let hidden = call_coord_tool(fx, tool, foreign_args).await;
    let missing = call_coord_tool(fx, tool, missing_args).await;
    assert_hidden(&hidden, &missing, foreign_id, missing_id);
}
