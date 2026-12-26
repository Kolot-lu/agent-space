//! Keeps `docs/mcp-tools.md` in sync with the live tool list.

use std::path::PathBuf;

const REGEN_HINT: &str = "run `UPDATE_MCP_DOCS=1 cargo test -p kas-mcp --test mcp_reference` to regenerate docs/mcp-tools.md";

fn doc_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/mcp-tools.md")
}

#[test]
fn mcp_tools_doc_is_current() {
    let rendered = kas_mcp::reference::tool_reference_markdown();
    let path = doc_path();
    if std::env::var_os("UPDATE_MCP_DOCS").is_some() {
        std::fs::create_dir_all(path.parent().expect("docs dir")).expect("create docs dir");
        std::fs::write(&path, &rendered).expect("write docs/mcp-tools.md");
        return;
    }
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        current == rendered,
        "docs/mcp-tools.md is stale: {REGEN_HINT}"
    );
}

#[test]
fn reference_has_no_local_details() {
    let rendered = kas_mcp::reference::tool_reference_markdown();
    for needle in ["/Users/", "/home/", "/var/folders", "Bearer ey"] {
        assert!(!rendered.contains(needle), "reference leaks {needle}");
    }
}
