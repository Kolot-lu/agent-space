//! Table runner: foreign id must look like a missing id, and B must stay still.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::setup::World;
use super::snap::snapshot;
use crate::common::{call_tool, tool_text};
use axum::http::StatusCode;
use serde_json::Value;

/// Caller role for one isolation row.
#[derive(Clone, Copy)]
pub(crate) enum Role {
    /// Project coordinator toolset.
    Coord,
    /// Project worker toolset.
    Worker,
}

/// One MCP call that names a B-side id.
pub(crate) struct Case {
    /// Row label for assertion messages.
    pub name: &'static str,
    /// MCP tool name.
    pub tool: &'static str,
    /// Token role on project A.
    pub role: Role,
    /// Arguments built from B's ids.
    pub foreign: Value,
    /// Same arguments with a random unknown id of the same kind.
    pub missing: Value,
    /// B id that must not leak into the error.
    pub foreign_id: String,
    /// Random id substituted in `missing`.
    pub missing_id: String,
    /// When true, the shared error text must contain `not found`.
    pub require_not_found: bool,
}

/// Builds a row whose only id is `foreign_id`.
pub(crate) fn id_case(
    name: &'static str,
    tool: &'static str,
    role: Role,
    key: &str,
    foreign_id: &str,
    extra: Value,
) -> Case {
    let missing_id = uuid::Uuid::new_v4().to_string();
    Case {
        name,
        tool,
        role,
        foreign: with_id(key, foreign_id, extra.clone()),
        missing: with_id(key, &missing_id, extra),
        foreign_id: foreign_id.to_owned(),
        missing_id,
        require_not_found: true,
    }
}

/// Same as [`id_case`], but accepts any shared failure text (used when the tool
/// reports a foreign repo as a validation error rather than `not found`).
pub(crate) fn same_error_case(
    name: &'static str,
    tool: &'static str,
    role: Role,
    key: &str,
    foreign_id: &str,
    extra: Value,
) -> Case {
    let mut case = id_case(name, tool, role, key, foreign_id, extra);
    case.require_not_found = false;
    case
}

fn with_id(key: &str, id: &str, extra: Value) -> Value {
    let mut args = extra;
    args[key] = Value::String(id.to_owned());
    args
}

/// Runs every row against one world.
pub(crate) async fn run_cases(world: &mut World, cases: Vec<Case>) {
    for case in cases {
        run_one(world, &case).await;
    }
}

async fn run_one(world: &mut World, case: &Case) {
    let before = snapshot(world).await;
    let token = world.token(case.role);
    let foreign = call_text(world, token, case.tool, &case.foreign).await;
    let missing = call_text(world, token, case.tool, &case.missing).await;
    assert_hidden(case, &foreign, &missing);
    let after = snapshot(world).await;
    assert_eq!(before, after, "{} changed project B", case.name);
}

async fn call_text(world: &World, token: &str, tool: &str, args: &Value) -> String {
    let (status, response) = call_tool(world.relay.mcp_router.clone(), token, tool, args).await;
    assert_eq!(status, StatusCode::OK, "{tool} http: {response}");
    if response.get("error").is_some() {
        return response.to_string();
    }
    let text = tool_text(&response);
    let failed = response.pointer("/result/isError").and_then(Value::as_bool) == Some(true);
    assert!(
        failed,
        "{tool} succeeded on a foreign or missing id: {text}"
    );
    text
}

fn assert_hidden(case: &Case, foreign: &str, missing: &str) {
    if case.require_not_found {
        assert!(
            foreign.contains("not found"),
            "{} foreign: {foreign}",
            case.name
        );
    } else {
        assert!(
            foreign.contains("error:"),
            "{} foreign: {foreign}",
            case.name
        );
    }
    assert_eq!(
        foreign.replace(&case.foreign_id, "id"),
        missing.replace(&case.missing_id, "id"),
        "{} foreign vs missing",
        case.name
    );
}
