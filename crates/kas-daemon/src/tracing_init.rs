//! Process-wide tracing subscriber setup.

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

/// Initialises the global tracing subscriber once.
///
/// Reads `RUST_LOG` when set; otherwise defaults to `info` for `kas_daemon`, `kas_server`,
/// `kas_app`, `kas_providers`, `kas_store` and `kas_runtime`. Logs go to stderr, and also
/// to `log_file` (appended) when given.
///
/// # Errors
/// Returns an error when the log file cannot be opened or a subscriber is already set
/// (safe to ignore on re-entry in tests).
pub fn init_tracing(log_file: Option<&Path>) -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "info,kas_daemon=info,kas_server=info,kas_app=info,kas_providers=info,kas_store=info,kas_runtime=info",
        )
    });
    let file_layer = log_file
        .map(|path| -> anyhow::Result<_> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new().create(true).append(true).open(path)?;
            Ok(fmt::layer()
                .with_ansi(false)
                .with_target(true)
                .with_writer(Mutex::new(file)))
        })
        .transpose()?;
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_target(true).with_writer(std::io::stderr))
        .with(file_layer)
        .try_init()
        .map_err(|err| anyhow::anyhow!("tracing init: {err}"))
}
