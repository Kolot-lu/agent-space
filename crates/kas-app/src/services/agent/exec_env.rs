//! Agent process env for `kas exec`: MCP base URL, bearer token and optional `kas` path.

use crate::ports::LaunchSpec;
use std::path::Path;

const MCP_SUFFIX: &str = "/mcp";

/// Adds `KAS_MCP_URL`, `KAS_AGENT_TOKEN` and, when set, `KAS_BIN` to `spec.extra_env`.
pub(super) fn add_exec_env(spec: &mut LaunchSpec, kas_bin: Option<&Path>) {
    if let Some(endpoint) = spec.mcp.as_ref() {
        spec.extra_env
            .insert("KAS_MCP_URL", mcp_base_url(&endpoint.url));
        spec.extra_env
            .insert("KAS_AGENT_TOKEN", endpoint.bearer_token.clone());
    }
    if let Some(bin) = kas_bin {
        spec.extra_env
            .insert("KAS_BIN", bin.to_string_lossy().into_owned());
    }
}

fn mcp_base_url(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    trimmed
        .strip_suffix(MCP_SUFFIX)
        .unwrap_or(trimmed)
        .to_owned()
}
