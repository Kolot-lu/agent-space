//! Agent providers: the ACP client, provider profiles and the headless fallback.
//!
//! Owns the ACP client, per-provider profiles (binaries, args, capabilities) and the headless
//! fallback path. CLI flags and ACP message shapes for talking to agents live only here.
//!
//! # Fake ACP agent
//!
//! The `fake-acp-agent` binary replays a JSON script over ACP stdio. Pass the script path as
//! argv or via `FAKE_ACP_SCRIPT`. Use [`AcpConnector::fake`] in tests with
//! `env!("CARGO_BIN_EXE_fake-acp-agent")`.
//!
//! Every provider process (sessions, headless turns, discovery, login, probes) is started
//! through the injected [`kas_app::ProcessSpawner`] (see [`ProviderRegistry::with_spawner`]);
//! this crate never spawns or kills processes itself.

mod acp;
mod attachments;
mod catalog;
mod cli;
mod connector_catalog;
mod error;
mod headless;
mod jsonl;
mod known;
mod limits;
mod process;
mod profile;
mod profiles;
mod registry;
mod setup;

pub use acp::{AcpAccountUsageProbe, AcpConnector, AcpModelDiscovery, DISCOVERY_TIMEOUT, steering};
pub use catalog::{
    CatalogSource, ModelCatalog, ModelCatalogEntry, catalog_snapshot, parse_models_from_acp_jsonl,
    parse_models_from_session_new,
};
pub use cli::ProviderClis;
pub use error::ProviderError;
pub use headless::{
    HeadlessConnector, RoutingConnector, extract_session_id, parse_headless_fixture,
    parse_headless_ndjson, parse_headless_ndjson_at,
};
pub use limits::{ErrorPayload, LimitDialect, classify_error, event_for_error};
pub use profile::{
    AuthParseFn, AuthParseResult, CheckCommand, FakeProfile, HealthCheckFn, LaunchEnvKind,
    ModeConfigMap, ModelConfigStyle, ProviderCapabilities, ProviderProfile, ProviderSetupSpec,
    TransportKind, session_additional_directories,
};
pub use profiles::{
    LIVE_PROVIDER_CHECK_ENV, adapter_file_name, managed_adapter, resolve_claude_acp_binary,
    resolve_cursor_agent_binary, resolve_opencode_binary,
};
pub use registry::ProviderRegistry;
pub use setup::{
    CliProviderAuth, ProfileProviderSetup, ProviderInstallPlanner, ProviderLaunchPrep, SearchRoots,
    allows_sign_in_url, extract_cursor_agent_url, extract_https_url, find_provider_cli,
    host_platform,
};
