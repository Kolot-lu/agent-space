//! MCP config files: server names only.

use super::walk::{Scan, read_hit};
use crate::error::IndexError;
use serde_json::Value;
use std::path::PathBuf;

/// An MCP configuration file and the server names it declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpConfigFound {
    /// Path relative to the repository root.
    pub path: PathBuf,
    /// Keys of `mcpServers` or `servers`.
    pub servers: Vec<String>,
}

const MCP_FILES: &[&str] = &[".mcp.json", ".cursor/mcp.json", ".vscode/mcp.json"];

/// Finds known MCP config paths and lists server names.
pub(crate) fn detect_mcp(scan: &Scan) -> Result<Vec<McpConfigFound>, IndexError> {
    let mut found = Vec::new();
    for file in &scan.files {
        let slash = super::walk::rel_slash(&file.rel);
        if !is_mcp_path(&slash) {
            continue;
        }
        let Some(text) = read_hit(file)? else {
            continue;
        };
        found.push(McpConfigFound {
            path: file.rel.clone(),
            servers: server_names(&text),
        });
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(found)
}

fn is_mcp_path(slash: &str) -> bool {
    MCP_FILES
        .iter()
        .any(|known| slash == *known || slash.ends_with(&format!("/{known}")))
}

fn server_names(text: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let map = value
        .get("mcpServers")
        .or_else(|| value.get("servers"))
        .and_then(Value::as_object);
    let Some(map) = map else {
        return Vec::new();
    };
    let mut names: Vec<String> = map.keys().cloned().collect();
    names.sort();
    names
}
