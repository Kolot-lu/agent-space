//! What a daemon needs to know to update itself.

use super::keys::UPDATE_KEYS;
use kas_runtime::update::resolve_exe;
use std::path::PathBuf;
use std::time::Duration;

/// Where releases are published; `KAS_UPDATE_FEED` overrides it.
pub const DEFAULT_FEED: &str = "https://github.com/Kolot-lu/agent-space";
/// Environment variable that replaces [`DEFAULT_FEED`].
pub const FEED_ENV: &str = "KAS_UPDATE_FEED";
/// How long a new binary must run before the update counts as healthy.
pub const HEALTH_DELAY: Duration = Duration::from_secs(30);

/// Settings of the self-update wiring. Tests build their own values.
#[derive(Debug, Clone)]
pub struct UpdateOptions {
    /// Base URL of the release feed; `None` turns checking off.
    pub feed_base: Option<String>,
    /// Version of the running binary.
    pub version: String,
    /// Public keys the checksum list is verified against.
    pub keys: Vec<[u8; 32]>,
    /// The running executable; `None` asks the OS.
    pub exe: Option<PathBuf>,
    /// Target triple of this build (names the release archive).
    pub triple: String,
    /// Time the new binary must stay up before the update is confirmed.
    pub health_delay: Duration,
}

impl UpdateOptions {
    /// No release feed: nothing is checked or downloaded. The default for tests and embedding.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            feed_base: None,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            keys: UPDATE_KEYS.to_vec(),
            exe: None,
            triple: env!("KAS_TARGET_TRIPLE").to_owned(),
            health_delay: HEALTH_DELAY,
        }
    }

    /// The production setup: GitHub Releases, or the feed named by `KAS_UPDATE_FEED`.
    #[must_use]
    pub fn from_env() -> Self {
        let base = std::env::var(FEED_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_FEED.to_owned());
        // Captured now: once an update has replaced the file, Linux reports the running
        // executable as `<path> (deleted)` and a restart could no longer find it.
        let exe = std::env::current_exe()
            .ok()
            .map(|exe| resolve_exe(&exe).unwrap_or(exe));
        Self {
            feed_base: Some(base),
            exe,
            ..Self::disabled()
        }
    }

    /// The running executable with symlinks resolved (the swap replaces the target).
    #[must_use]
    pub fn exe_path(&self) -> PathBuf {
        let exe = self
            .exe
            .clone()
            .or_else(|| std::env::current_exe().ok())
            .unwrap_or_default();
        resolve_exe(&exe).unwrap_or(exe)
    }
}

#[cfg(test)]
mod tests {
    use super::UpdateOptions;

    #[test]
    fn the_production_options_carry_the_executable_captured_at_construction() {
        let options = UpdateOptions::from_env();
        let running = std::env::current_exe().expect("current exe");
        assert_eq!(
            options.exe.as_deref(),
            Some(running.canonicalize().expect("resolve").as_path())
        );
        assert_eq!(options.exe_path(), running.canonicalize().expect("resolve"));
    }
}
