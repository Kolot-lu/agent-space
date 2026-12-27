//! Process configuration loaded once at startup.

use crate::secrets_backend::SecretsBackend;
use crate::update::UpdateOptions;
use kas_remote::IrohSettings;
use std::net::SocketAddr;
use std::path::PathBuf;

/// Qualifier / organization / application for [`directories::ProjectDirs`].
/// Matches the app id `lu.kolot.kas`.
const PROJECT_QUALIFIER: &str = "lu";
const PROJECT_ORGANIZATION: &str = "kolot";
const PROJECT_APPLICATION: &str = "kas";

/// Default UI bind address (`127.0.0.1:7420`).
#[must_use]
pub fn default_bind_addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 7420))
}

/// Platform data directory for Kolot Agent Space (`directories` project dirs).
///
/// # Errors
/// Returns an error when the OS data directory cannot be resolved.
pub fn default_data_dir() -> anyhow::Result<PathBuf> {
    let dirs = directories::ProjectDirs::from(
        PROJECT_QUALIFIER,
        PROJECT_ORGANIZATION,
        PROJECT_APPLICATION,
    )
    .ok_or_else(|| anyhow::anyhow!("could not resolve project data directory"))?;
    Ok(dirs.data_dir().to_path_buf())
}

/// Daemon configuration: paths, bind address, auth token and default provider.
#[derive(Debug, Clone)]
pub struct Config {
    /// Root directory for the SQLite database and worktrees.
    pub data_dir: PathBuf,
    /// Bearer token expected from UI WebSocket clients.
    pub ui_token: String,
    /// Address the UI WebSocket server binds to.
    pub bind_addr: SocketAddr,
    /// Default provider id for global model defaults (`claude` unless configured).
    pub provider_default: String,
    /// Whether the daemon may listen on a non-loopback address (`--allow-remote`).
    pub allow_remote: bool,
    /// Accept paired devices over iroh when set (`--iroh`); no TCP port is opened for it.
    pub iroh: Option<IrohSettings>,
    /// Self-update wiring; the default checks nothing (see [`UpdateOptions::from_env`]).
    pub update: UpdateOptions,
    /// Who started this process (`kas serve --started-by`, `--supervised`).
    pub started_by: kas_server::StartedBy,
    /// Where secret values are kept (see [`SecretsBackend::from_env`]).
    pub secrets_backend: SecretsBackend,
}

impl Config {
    /// Builds a config from already-resolved values.
    #[must_use]
    pub fn new(
        data_dir: PathBuf,
        ui_token: String,
        bind_addr: SocketAddr,
        provider_default: String,
    ) -> Self {
        Self {
            data_dir,
            ui_token,
            bind_addr,
            provider_default,
            allow_remote: false,
            iroh: None,
            update: UpdateOptions::disabled(),
            started_by: kas_server::StartedBy::Manual,
            secrets_backend: SecretsBackend::Keychain,
        }
    }

    /// Returns the config with non-loopback listening allowed or refused.
    #[must_use]
    pub fn with_allow_remote(mut self, allow_remote: bool) -> Self {
        self.allow_remote = allow_remote;
        self
    }

    /// Returns the config with the iroh endpoint on (`Some`) or off (`None`).
    #[must_use]
    pub fn with_iroh(mut self, iroh: Option<IrohSettings>) -> Self {
        self.iroh = iroh;
        self
    }

    /// Returns the config with the given self-update wiring.
    #[must_use]
    pub fn with_update(mut self, update: UpdateOptions) -> Self {
        self.update = update;
        self
    }

    /// Returns the config with who started the process.
    #[must_use]
    pub fn with_started_by(mut self, started_by: kas_server::StartedBy) -> Self {
        self.started_by = started_by;
        self
    }

    /// Returns the config with the given secret backend.
    #[must_use]
    pub fn with_secrets_backend(mut self, secrets_backend: SecretsBackend) -> Self {
        self.secrets_backend = secrets_backend;
        self
    }

    /// Path of the SQLite database under [`Self::data_dir`].
    #[must_use]
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("kas.db")
    }

    /// Base directory for agent git worktrees.
    #[must_use]
    pub fn worktrees_dir(&self) -> PathBuf {
        self.data_dir.join("worktrees")
    }
}

#[cfg(test)]
mod tests {
    use super::default_data_dir;

    /// Exact `directories` `ProjectDirs` paths for `("lu", "kolot", "kas")`.
    #[test]
    fn default_data_dir_matches_directories_identity() {
        let actual = default_data_dir().expect("data dir");
        let expected = directories::ProjectDirs::from("lu", "kolot", "kas")
            .expect("project dirs")
            .data_dir()
            .to_path_buf();
        assert_eq!(actual, expected);

        #[cfg(target_os = "macos")]
        {
            let home = std::env::var("HOME").expect("HOME");
            assert_eq!(
                actual,
                std::path::PathBuf::from(format!(
                    "{home}/Library/Application Support/lu.kolot.kas"
                ))
            );
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let expected = if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
                std::path::PathBuf::from(xdg).join("kas")
            } else {
                let home = std::env::var("HOME").expect("HOME");
                std::path::PathBuf::from(home).join(".local/share/kas")
            };
            assert_eq!(actual, expected);
        }
        #[cfg(windows)]
        {
            let app_data = std::env::var("APPDATA").expect("APPDATA");
            assert_eq!(
                actual,
                std::path::PathBuf::from(app_data)
                    .join("kolot")
                    .join("kas")
                    .join("data")
            );
        }
    }
}
