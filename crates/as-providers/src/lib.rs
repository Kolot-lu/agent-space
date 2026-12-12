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
mod error;
mod profile;
mod profiles;
mod registry;

pub use acp::AcpConnector;
pub use error::ProviderError;
pub use profile::{FakeProfile, ProviderProfile};
pub use profiles::{CLAUDE_SUPPORTS_MCP, LIVE_PROVIDER_CHECK_ENV, resolve_claude_acp_binary};
pub use registry::ProviderRegistry;
