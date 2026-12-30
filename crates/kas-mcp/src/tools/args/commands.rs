//! Commands tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// One environment binding for `run_command`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct EnvVarArgs {
    /// Variable name.
    pub key: String,
    /// Variable value.
    pub value: String,
}

/// `run_command` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RunCommandArgs {
    /// Argument vector including the program.
    pub argv: Vec<String>,
    /// One plain line (up to 80 characters) on what the command is for, shown to the user on the
    /// Commands page. Optional.
    #[serde(default)]
    pub description: Option<String>,
    /// Absolute cwd inside the project or agent workspace.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Optional class: test, e2e, build, server, other.
    #[serde(default)]
    pub class: Option<String>,
    /// Wait mode: `notify` (default) or `detached`.
    #[serde(default)]
    pub wait: Option<String>,
    /// Extra environment bindings.
    #[serde(default)]
    pub env: Vec<EnvVarArgs>,
    /// Secret names to inject as environment variables.
    #[serde(default)]
    pub secrets: Option<Vec<String>>,
    /// Environment label for secret lookup.
    #[serde(default)]
    pub secret_env: Option<String>,
    /// Repo id used to prefer a repo-scoped secret.
    #[serde(default)]
    pub secret_repo: Option<String>,
}

/// Command id argument.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CommandRefArgs {
    /// Command run id (uuid).
    pub id: String,
}

/// `command_output` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CommandOutputArgs {
    /// Command run id (uuid).
    pub id: String,
    /// Trailing lines to return (default 40, max 400).
    #[serde(default)]
    pub tail: Option<u32>,
}

/// `search_command_output` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SearchCommandOutputArgs {
    /// Command run id (uuid).
    pub id: String,
    /// Case-insensitive substring to find.
    pub query: String,
    /// Context lines around each hit (default 1).
    #[serde(default)]
    pub context: Option<u32>,
    /// Max hits to return (default 20).
    #[serde(default)]
    pub max_hits: Option<u32>,
}

/// `read_command_output` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ReadCommandOutputArgs {
    /// Command run id (uuid).
    pub id: String,
    /// 1-based start line.
    pub from: u32,
    /// How many lines to return (default 100, max 400).
    #[serde(default)]
    pub lines: Option<u32>,
}

/// `kill_command` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct KillCommandArgs {
    /// Command run id (uuid).
    pub id: String,
    /// Optional reason shown to the owning agent.
    #[serde(default)]
    pub reason: Option<String>,
}

/// `list_commands` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListCommandsArgs {
    /// Restrict to one agent (coordinator only; workers always see their own).
    #[serde(default)]
    pub agent: Option<String>,
    /// When true, include recently finished runs.
    #[serde(default)]
    pub finished: bool,
}

/// `set_command_limits` arguments (omitted fields keep current values).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetCommandLimitsArgs {
    /// Max concurrent heavy commands.
    #[serde(default)]
    pub heavy_cap: Option<u32>,
    /// Min available RAM percent to start heavy work.
    #[serde(default)]
    pub min_ram_available_percent: Option<u8>,
    /// Max CPU percent to start heavy work.
    #[serde(default)]
    pub max_cpu_percent: Option<u8>,
    /// Used-RAM percent that triggers the act policy.
    #[serde(default)]
    pub act_ram_percent: Option<u8>,
    /// Memory act policy: `warn`, `ask`, or `auto`.
    #[serde(default)]
    pub memory_policy: Option<String>,
}
