//! Built-in MCP server catalog. Commands and URLs are public defaults.

use kas_domain::{McpTransport, RoleFilter};
use std::sync::OnceLock;

/// One catalog template the UI can instantiate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    /// Stable catalog id.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Short description.
    pub description: &'static str,
    /// Transport template. Filesystem uses `.` as the project-root placeholder.
    pub transport: McpTransport,
    /// Env or header names the user must fill. Values are never stored here.
    pub required_env: &'static [&'static str],
    /// Suggested role filter.
    pub roles_hint: RoleFilter,
}

static CATALOG: OnceLock<Vec<CatalogEntry>> = OnceLock::new();

/// Built-in catalog: github, playwright, filesystem, shadcn, figma.
#[must_use]
pub fn list_catalog() -> &'static [CatalogEntry] {
    CATALOG.get_or_init(build_catalog)
}

fn stdio(args: &[&str]) -> McpTransport {
    McpTransport::Stdio {
        command: "npx".into(),
        args: args.iter().map(|item| (*item).to_owned()).collect(),
        env: Vec::new(),
    }
}

fn build_catalog() -> Vec<CatalogEntry> {
    vec![
        entry(
            "github",
            "GitHub",
            "GitHub issues, pull requests and repository metadata.",
            stdio(&["-y", "@modelcontextprotocol/server-github"]),
            &["GITHUB_PERSONAL_ACCESS_TOKEN"],
        ),
        entry(
            "playwright",
            "Playwright",
            "Browser automation through Playwright.",
            stdio(&["-y", "@playwright/mcp@latest"]),
            &[],
        ),
        entry(
            "filesystem",
            "Filesystem",
            "Read and write files under the project root.",
            stdio(&["-y", "@modelcontextprotocol/server-filesystem", "."]),
            &[],
        ),
        entry(
            "shadcn",
            "shadcn",
            "shadcn/ui component registry helpers.",
            stdio(&["-y", "shadcn@latest", "mcp"]),
            &[],
        ),
        entry(
            "figma",
            "Figma",
            "Figma files and design tokens over HTTP.",
            McpTransport::Http {
                url: "https://mcp.figma.com/mcp".into(),
                headers: Vec::new(),
            },
            &["FIGMA_API_KEY"],
        ),
    ]
}

fn entry(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    transport: McpTransport,
    required_env: &'static [&'static str],
) -> CatalogEntry {
    CatalogEntry {
        id,
        name,
        description,
        transport,
        required_env,
        roles_hint: RoleFilter::All,
    }
}
