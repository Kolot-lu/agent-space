//! Read `.mcp.json` and `.cursor/mcp.json` from each project repo. Never writes.

use super::parse::{ParsedServer, parse_mcp_json};
use crate::AppResult;
use crate::ports::RepoFiles;
use kas_domain::{Project, ToolSource};

const MCP_FILES: [&str; 2] = [".mcp.json", ".cursor/mcp.json"];
const MCP_FILE_MAX_BYTES: u64 = 256 * 1024;

/// One repo-file server plus the path it came from.
pub(super) struct RepoServer {
    pub parsed: ParsedServer,
    pub source: ToolSource,
}

/// Reads MCP files from every repo root. Unreadable or oversized files are skipped.
pub(super) async fn read_repo_servers(
    files: &dyn RepoFiles,
    project: &Project,
) -> AppResult<Vec<RepoServer>> {
    let mut items = Vec::new();
    for repo in project.repos() {
        for path in MCP_FILES {
            let Some(text) = files.read(repo.path(), path, MCP_FILE_MAX_BYTES).await? else {
                continue;
            };
            let Ok(parsed) = parse_mcp_json(&text) else {
                continue;
            };
            for server in parsed {
                items.push(RepoServer {
                    parsed: server,
                    source: ToolSource::Repo {
                        path: path.to_owned(),
                    },
                });
            }
        }
    }
    Ok(items)
}
