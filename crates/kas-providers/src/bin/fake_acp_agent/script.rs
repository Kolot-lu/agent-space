//! JSON script schema and loader for `fake-acp-agent`.
//!
//! # Script schema
//!
//! ```json
//! {
//!   "session_id": "sess-1",
//!   "turns": [
//!     {
//!       "on_prompt_contains": "hello",
//!       "updates": [
//!         {"type": "assistant_text", "text": "hi"},
//!         {"type": "turn_finished", "stop_reason": "end_turn"}
//!       ]
//!     }
//!   ]
//! }
//! ```
//!
//! Optional per-update `delay_ms` sleeps before emitting that update (for cancel tests).
//! A turn may include `permission` + `after_permission` instead of (or with empty) `updates`.
//!
//! Optional `session_new` adds `configOptions` / `models` to the `session/new` response
//! (for model-discovery tests). `hang_on_session_new: true` never answers `session/new`.
//! `refuse_session_new` / `refuse_initialize` (a message) answer that request with an error.
//!
//! Optional `prompt_capabilities: { "image": bool, "embedded_context": bool }` is returned on
//! `initialize`. Optional turn field `echo_blocks: true` answers with one assistant text
//! `blocks: text,image(image/png),resource(text/plain)` listing the received block kinds in order.
//!
//! Update types `compaction` (optional `status`) and `legacy_compaction` emit the two compaction
//! signals a provider can send.
//!
//! Optional `quota: { "pools": [...] }` uses the ACP quota wire shape. When present the agent
//! advertises `quota: {}` on initialize, answers `quota/status` with that snapshot, and sends
//! one `quota/status_update` after `session/new`. `hang_on_quota_status: true` never answers
//! `quota/status` and keeps other requests unblocked.
//!
//! Optional per-turn `usage: { "input": 1200, "output": 340, "cache_read": 0, "cache_write": 0 }`
//! is returned on the prompt result and also emitted as one ACP `usage_update`. The client maps
//! the prompt-result counts onto billed token usage.
//!
//! Optional `initialize_meta` is returned as `_meta` on initialize; with
//! `{"steering": {"supported": true}}` the agent advertises `_session/steering` (see `steer`).

use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Root JSON script loaded by the fake agent.
///
/// `session_id` is returned from `session/new`. Each turn matches the first unused entry whose
/// `on_prompt_contains` is a substring of the prompt text.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Script {
    pub(crate) session_id: String,
    #[serde(default)]
    pub(crate) turns: Vec<TurnScript>,
    /// Extra fields merged into the `session/new` result (configOptions, models, …).
    #[serde(default)]
    pub(crate) session_new: Option<Value>,
    /// When true, `session/new` never responds (discovery timeout tests).
    #[serde(default)]
    pub(crate) hang_on_session_new: bool,
    /// When set, `session/new` is refused with this message (a CLI that will not open a folder).
    #[serde(default)]
    pub(crate) refuse_session_new: Option<String>,
    /// When set, `initialize` is refused with this message.
    #[serde(default)]
    pub(crate) refuse_initialize: Option<String>,
    /// When true, `session/set_config_option` never responds (mode-switch hang tests).
    #[serde(default)]
    pub(crate) hang_on_set_config_option: bool,
    /// Prompt capabilities advertised in `initialize`. Omitted means both flags false.
    #[serde(default)]
    pub(crate) prompt_capabilities: Option<PromptCapabilitiesScript>,
    /// ACP quota snapshot (`{ "pools": [...] }`). Omitted means the agent has no quota support.
    #[serde(default)]
    pub(crate) quota: Option<Value>,
    /// When true, `quota/status` never responds (non-blocking usage-read tests).
    #[serde(default)]
    pub(crate) hang_on_quota_status: bool,
    /// `_meta` returned on `initialize` (for example the steering advertisement).
    #[serde(default)]
    pub(crate) initialize_meta: Option<serde_json::Map<String, Value>>,
}

/// Fake-agent `prompt_capabilities` advertised at `initialize`.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PromptCapabilitiesScript {
    #[serde(default)]
    pub(crate) image: bool,
    #[serde(default)]
    pub(crate) embedded_context: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct TurnScript {
    pub(crate) on_prompt_contains: String,
    #[serde(default)]
    pub(crate) updates: Vec<UpdateScript>,
    #[serde(default)]
    pub(crate) permission: Option<PermissionScript>,
    #[serde(default)]
    pub(crate) after_permission: Vec<UpdateScript>,
    /// When true, reply with `blocks: …` listing received prompt block kinds.
    #[serde(default)]
    pub(crate) echo_blocks: bool,
    /// When set, emit one ACP `usage_update` after the turn's updates.
    #[serde(default)]
    pub(crate) usage: Option<UsageScript>,
}

/// Per-turn billed token counts for the fake agent.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct UsageScript {
    pub(crate) input: u64,
    #[serde(default)]
    pub(crate) output: u64,
    #[serde(default)]
    pub(crate) cache_read: u64,
    #[serde(default)]
    pub(crate) cache_write: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PermissionScript {
    pub(crate) tool_title: String,
    pub(crate) description: String,
    pub(crate) options: Vec<OptionScript>,
    /// Structured tool name (for example `mcp__kas__list_agents`); optional.
    #[serde(default)]
    pub(crate) tool_name: Option<String>,
    /// File the tool call touches, sent as its one location; optional.
    #[serde(default)]
    pub(crate) path: Option<String>,
    /// MCP server announced for this call in a `session/update` before the request, the way
    /// Cursor does it; optional.
    #[serde(default)]
    pub(crate) announced_mcp: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct OptionScript {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) kind: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum UpdateScript {
    AssistantText {
        text: String,
        #[serde(default)]
        delay_ms: u64,
    },
    Thought {
        text: String,
        #[serde(default)]
        delay_ms: u64,
    },
    /// Emits the bearer token this agent received in `session/new`'s `mcpServers` (empty string
    /// if none) as an assistant-text chunk, so a test can verify the real MCP credential wiring
    /// instead of reaching into the daemon's token registry.
    EchoMcpToken {
        #[serde(default)]
        delay_ms: u64,
    },
    TurnFinished {
        stop_reason: String,
        #[serde(default)]
        delay_ms: u64,
    },
    /// Emits a completed tool call whose result text is `text`.
    ToolResult {
        text: String,
        #[serde(default)]
        delay_ms: u64,
    },
    /// Emits an ACP `compaction_update` with `status` (`in_progress`, `completed`, `failed`,
    /// `cancelled`; default `completed`).
    Compaction {
        #[serde(default)]
        status: Option<String>,
        #[serde(default)]
        delay_ms: u64,
    },
    /// Emits the legacy Claude compaction shape: a `compact` tool call, then its completion.
    LegacyCompaction {
        #[serde(default)]
        delay_ms: u64,
    },
}

pub(crate) fn resolve_script_path() -> Result<PathBuf, String> {
    let mut args = std::env::args().skip(1);
    if let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            return Err(
                "fake-acp-agent: scripted ACP agent\n\nUsage:\n  fake-acp-agent <script.json>\n  FAKE_ACP_SCRIPT=<script.json> fake-acp-agent\n"
                    .to_owned(),
            );
        }
        return Ok(PathBuf::from(arg));
    }
    std::env::var_os("FAKE_ACP_SCRIPT")
        .map(PathBuf::from)
        .ok_or_else(|| {
            "missing script path: pass argv or set FAKE_ACP_SCRIPT (see --help)".to_owned()
        })
}

pub(crate) fn load_script(path: &Path) -> Result<Script, String> {
    let raw = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_json::from_str(&raw).map_err(|err| err.to_string())
}

pub(crate) fn match_turn<'a>(
    turns: &'a [TurnScript],
    used: &mut [bool],
    prompt: &str,
) -> Option<&'a TurnScript> {
    for (index, turn) in turns.iter().enumerate() {
        if used.get(index).copied().unwrap_or(true) {
            continue;
        }
        if prompt.contains(&turn.on_prompt_contains) {
            if let Some(slot) = used.get_mut(index) {
                *slot = true;
            }
            return Some(turn);
        }
    }
    None
}
