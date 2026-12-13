//! Process-wide tracing subscriber setup.

use tracing_subscriber::EnvFilter;

/// Initialises the global tracing subscriber once.
///
/// Reads `RUST_LOG` when set; otherwise defaults to `info` for `kas_daemon`, `kas_server`,
/// `kas_app`, `kas_providers`, `kas_store` and `kas_runtime`.
///
/// # Errors
/// Returns an error when a subscriber is already set (safe to ignore on re-entry in tests).
pub fn init_tracing() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "info,kas_daemon=info,kas_server=info,kas_app=info,kas_providers=info,kas_store=info,kas_runtime=info",
        )
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init()
        .map_err(|err| anyhow::anyhow!("tracing init: {err}"))
}
