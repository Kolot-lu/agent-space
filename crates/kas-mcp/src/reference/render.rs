//! Markdown rendering of the tool reference.

use super::areas::{AREAS, OTHER};
use super::schema::{Param, params};
use crate::handler::McpHandler;
use rmcp::model::Tool;
use std::collections::BTreeSet;
use std::fmt::Write;

const STUB_PREFIX: &str = "Not implemented yet:";

const INTRO: &str = "\
Kolot Agent Space exposes its coordination features as [MCP](https://modelcontextprotocol.io) tools.
Agents started by Kolot Agent Space get them automatically: the daemon serves MCP over streamable HTTP at
`/mcp`, registers the endpoint with each agent it starts and gives every agent its own bearer token.
External AI apps use the same endpoint and the same tools.

There are two toolsets. The **coordinator** toolset is for the agent that plans work, assigns tasks and
reviews results. The **worker** toolset is for agents that do a task. Both share the common tools
(messaging, memory, rules, commands, secrets, storage). A tool that is not in your toolset is not listed
for you, and coordinator tools reject worker tokens.

Tools answer with short text. Parameters marked *required* must be sent; the rest are optional.
Tools that are declared but not implemented yet are left out of this reference.";

struct Entry {
    tool: Tool,
    coordinator: bool,
    worker: bool,
}

/// Renders the full reference as markdown. Deterministic: areas in a fixed order, tools by name.
#[must_use]
pub fn tool_reference_markdown() -> String {
    let coordinator = names(&McpHandler::coordinator_tool_router().list_all());
    let worker = names(&McpHandler::worker_tool_router().list_all());
    let mut seen = BTreeSet::new();
    let mut sections = Vec::new();
    for area in AREAS {
        let mut tools = Vec::new();
        for router in area.routers {
            tools.extend(router().list_all());
        }
        sections.push((area.title, area.intro, take_new(tools, &mut seen)));
    }
    let leftovers = leftover_tools(&coordinator, &worker, &seen);
    if !leftovers.is_empty() {
        sections.push((OTHER.0, OTHER.1, leftovers));
    }
    let mut out = String::from("# MCP tool reference\n\n");
    out.push_str("<!-- Generated from the live tool list. Do not edit by hand. -->\n\n");
    out.push_str(INTRO);
    let _ = write!(
        out,
        "\n\nCoordinator toolset: {} tools. Worker toolset: {} tools.\n\n## Areas\n\n",
        coordinator.len(),
        worker.len()
    );
    for (title, _, tools) in &sections {
        if !tools.is_empty() {
            let _ = writeln!(out, "- [{title}](#{})", anchor(title));
        }
    }
    for (title, intro, tools) in sections {
        if tools.is_empty() {
            continue;
        }
        let _ = write!(out, "\n## {title}\n\n{intro}\n");
        for tool in tools {
            let entry = Entry {
                coordinator: coordinator.contains(tool.name.as_ref()),
                worker: worker.contains(tool.name.as_ref()),
                tool,
            };
            out.push_str(&render_tool(&entry));
        }
    }
    out
}

fn names(tools: &[Tool]) -> BTreeSet<String> {
    tools
        .iter()
        .filter(|t| !is_stub(t))
        .map(|t| t.name.to_string())
        .collect()
}

fn is_stub(tool: &Tool) -> bool {
    tool.description
        .as_deref()
        .is_some_and(|d| d.starts_with(STUB_PREFIX))
}

/// Tools not yet listed in an earlier area, stubs dropped, sorted by name.
fn take_new(tools: Vec<Tool>, seen: &mut BTreeSet<String>) -> Vec<Tool> {
    let mut fresh: Vec<Tool> = tools
        .into_iter()
        .filter(|t| !is_stub(t) && seen.insert(t.name.to_string()))
        .collect();
    fresh.sort_by(|a, b| a.name.cmp(&b.name));
    fresh
}

fn leftover_tools(
    coordinator: &BTreeSet<String>,
    worker: &BTreeSet<String>,
    seen: &BTreeSet<String>,
) -> Vec<Tool> {
    let mut all = McpHandler::coordinator_tool_router().list_all();
    all.extend(McpHandler::worker_tool_router().list_all());
    let mut seen = seen.clone();
    let wanted: Vec<Tool> = all
        .into_iter()
        .filter(|t| coordinator.contains(t.name.as_ref()) || worker.contains(t.name.as_ref()))
        .collect();
    take_new(wanted, &mut seen)
}

fn anchor(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn roles(entry: &Entry) -> &'static str {
    match (entry.coordinator, entry.worker) {
        (true, true) => "coordinator, worker",
        (true, false) => "coordinator",
        _ => "worker",
    }
}

fn render_tool(entry: &Entry) -> String {
    let tool = &entry.tool;
    let mut out = format!("\n### {}\n\nRoles: {}.\n\n", tool.name, roles(entry));
    let description = tool.description.as_deref().unwrap_or("").trim();
    if !description.is_empty() {
        let _ = write!(out, "{description}\n\n");
    }
    let rows = params(&tool.input_schema);
    if rows.is_empty() {
        out.push_str("No parameters.\n");
    } else {
        out.push_str("| Parameter | Type | Required | Description |\n| --- | --- | --- | --- |\n");
        for row in &rows {
            out.push_str(&param_line(row));
        }
    }
    out
}

fn param_line(p: &Param) -> String {
    let required = if p.required { "yes" } else { "no" };
    let description = p.description.replace('|', "\\|");
    format!("| `{}` | {} | {required} | {description} |\n", p.name, p.ty)
}
