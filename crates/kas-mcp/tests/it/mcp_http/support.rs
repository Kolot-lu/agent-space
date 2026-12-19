//! Shared helpers for MCP HTTP tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::Fixture;
use crate::common::http::{call_coord_tool, post_ok, tools_array};
use crate::common::{INIT_BODY, LIST_BODY};
use serde_json::Value;
use std::collections::HashSet;

/// Every tool must have a unique name and an object-root `inputSchema`.
pub(crate) fn assert_toolset_shape(tools: &[Value]) {
    assert!(
        !tools.is_empty(),
        "tools/list must return at least one tool"
    );
    let mut names = HashSet::new();
    for tool in tools {
        let name = tool.get("name").and_then(Value::as_str).expect("tool name");
        assert!(
            names.insert(name.to_owned()),
            "duplicate tool name `{name}`"
        );
        let schema = tool.get("inputSchema").expect("inputSchema present");
        assert_eq!(
            schema.get("type"),
            Some(&Value::String("object".into())),
            "tool `{name}` inputSchema root must be type object, got {schema}"
        );
        assert!(
            schema.get("$ref").is_none(),
            "tool `{name}` inputSchema must not use a root $ref: {schema}"
        );
        assert!(
            schema.get("oneOf").is_none() && schema.get("anyOf").is_none(),
            "tool `{name}` inputSchema must not use root oneOf/anyOf: {schema}"
        );
    }
}

pub(crate) async fn assert_tools_list_shape(router: axum::Router, token: &str) {
    let _ = post_ok(router.clone(), token, INIT_BODY).await;
    let listed = post_ok(router, token, LIST_BODY).await;
    assert_toolset_shape(tools_array(&listed));
}

pub(crate) async fn call_tool(fx: &Fixture, name: &str, args: &str) -> String {
    call_coord_tool(fx, name, args).await
}
