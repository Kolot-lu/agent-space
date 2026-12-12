//! Process-wide tracing subscriber setup.

use tracing_subscriber::EnvFilter;

/// Initialises the global tracing subscriber once.
///
/// Reads `RUST_LOG` when set; otherwise defaults to `info` for `as_daemon`, `as_server`,
/// `as_app`, `as_providers`, `as_store` and `as_runtime`.
///
/// # Errors
/// Returns an error when a subscriber is already set (safe to ignore on re-entry in tests).
pub fn init_tracing() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "info,as_daemon=info,as_server=info,as_app=info,as_providers=info,as_store=info,as_runtime=info",
        )
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init()
        .map_err(|err| anyhow::anyhow!("tracing init: {err}"))
}
