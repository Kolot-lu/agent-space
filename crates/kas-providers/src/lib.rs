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
//! Process spawning for this crate currently uses `tokio::process` directly inside the ACP
//! connector; a shared process runner will take over later.

mod acp;
mod attachments;
mod catalog;
mod connector_catalog;
mod error;
mod headless;
mod jsonl;
mod known;
mod limits;
mod profile;
mod profiles;
mod registry;
mod setup;

pub use acp::{AcpConnector, AcpModelDiscovery, DISCOVERY_TIMEOUT};
pub use catalog::{
    CatalogSource, ModelCatalog, ModelCatalogEntry, catalog_snapshot, parse_models_from_acp_jsonl,
    parse_models_from_session_new,
};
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
    LIVE_PROVIDER_CHECK_ENV, resolve_claude_acp_binary, resolve_cursor_agent_binary,
    resolve_opencode_binary,
};
pub use registry::ProviderRegistry;
pub use setup::{
    CliProviderAuth, ProfileProviderSetup, ProviderInstallPlanner, ProviderLaunchPrep, SearchRoots,
    allows_sign_in_url, extract_cursor_agent_url, extract_https_url, host_platform,
};
