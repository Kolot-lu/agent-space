//! [`GitSetupPort`](kas_app::ports::GitSetupPort): detect git, read and save the global identity.

use super::cmd::git_raw;
use super::setup_install::{self, Os};
use kas_app::ports::{GitInstall, GitSetup, GitSetupPort, validate_identity};
use kas_app::{AppError, AppResult};
use std::ffi::OsStr;
use std::path::PathBuf;

/// Reads and changes the git of this device.
#[derive(Debug, Default, Clone)]
pub struct SystemGitSetup {
    /// Global config file to use instead of the user's own (tests).
    global_config: Option<PathBuf>,
}

impl SystemGitSetup {
    /// Uses the user's real global git configuration.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            global_config: None,
        }
    }

    /// Reads and writes `config` as the global git configuration (`GIT_CONFIG_GLOBAL`).
    #[must_use]
    pub fn with_global_config(config: PathBuf) -> Self {
        Self {
            global_config: Some(config),
        }
    }

    /// `git <args>` in the temp folder; `None` when git cannot run.
    async fn run(&self, args: &[&str]) -> Option<(bool, String, String)> {
        let cwd = std::env::temp_dir();
        let env: Vec<(&str, &OsStr)> = self
            .global_config
            .iter()
            .map(|path| ("GIT_CONFIG_GLOBAL", path.as_os_str()))
            .collect();
        let out = git_raw(&cwd, args, &env).await.ok()?;
        Some((out.status_success, out.stdout, out.stderr))
    }

    async fn global_value(&self, key: &str) -> Option<String> {
        let (ok, stdout, _) = self.run(&["config", "--global", "--get", key]).await?;
        let value = stdout.trim();
        (ok && !value.is_empty()).then(|| value.to_owned())
    }

    fn install_route(os: Os) -> GitInstall {
        setup_install::route(os, &setup_install::read_os_release())
    }
}

#[async_trait::async_trait]
impl GitSetupPort for SystemGitSetup {
    async fn read(&self) -> AppResult<GitSetup> {
        let install = Self::install_route(Os::current());
        let Some((true, stdout, _)) = self.run(&["--version"]).await else {
            return Ok(GitSetup {
                installed: false,
                version: None,
                name: None,
                email: None,
                install,
            });
        };
        Ok(GitSetup {
            installed: true,
            version: Some(parse_version(&stdout)),
            name: self.global_value("user.name").await,
            email: self.global_value("user.email").await,
            install,
        })
    }

    async fn install(&self) -> AppResult<GitSetup> {
        setup_install::run_installer(Os::current()).await?;
        self.read().await
    }

    async fn set_identity(&self, name: &str, email: &str) -> AppResult<GitSetup> {
        let (name, email) = validate_identity(name, email)?;
        for (key, value) in [("user.name", name), ("user.email", email)] {
            let ran = self
                .run(&["config", "--global", key, value.as_str()])
                .await
                .ok_or_else(|| AppError::Runtime("git is not installed".to_owned()))?;
            if !ran.0 {
                return Err(AppError::Runtime(format!(
                    "could not save {key}: {}",
                    ran.2.trim()
                )));
            }
        }
        self.read().await
    }
}

/// `git version 2.45.0 (Apple Git-154)` → `2.45.0 (Apple Git-154)`.
fn parse_version(output: &str) -> String {
    let line = output.lines().next().unwrap_or_default().trim();
    line.strip_prefix("git version ").unwrap_or(line).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_drops_the_prefix() {
        assert_eq!(
            parse_version("git version 2.45.0 (Apple Git-154)\n"),
            "2.45.0 (Apple Git-154)"
        );
        assert_eq!(parse_version("git version 2.39.2\n"), "2.39.2");
    }

    fn temp_setup() -> (tempfile::TempDir, SystemGitSetup) {
        let dir = tempfile::tempdir().unwrap();
        let setup = SystemGitSetup::with_global_config(dir.path().join("gitconfig"));
        (dir, setup)
    }

    #[tokio::test]
    async fn reads_an_empty_global_config_as_no_identity() {
        let (_dir, setup) = temp_setup();
        let read = setup.read().await.unwrap();
        assert!(read.installed);
        assert!(read.version.is_some());
        assert_eq!((read.name, read.email), (None, None));
    }

    #[tokio::test]
    async fn saves_the_identity_into_the_given_global_config() {
        let (dir, setup) = temp_setup();
        let saved = setup
            .set_identity("  Dev ", "dev@example.com")
            .await
            .unwrap();
        assert_eq!(saved.name.as_deref(), Some("Dev"));
        assert_eq!(saved.email.as_deref(), Some("dev@example.com"));
        let file = std::fs::read_to_string(dir.path().join("gitconfig")).unwrap();
        assert!(file.contains("dev@example.com"));
        assert_eq!(setup.read().await.unwrap().name.as_deref(), Some("Dev"));
    }

    #[tokio::test]
    async fn refuses_an_empty_name_or_bad_email_without_writing() {
        let (dir, setup) = temp_setup();
        for (name, email) in [("", "dev@example.com"), ("Dev", "dev")] {
            let err = setup.set_identity(name, email).await.unwrap_err();
            assert!(matches!(err, AppError::Validation(_)));
        }
        assert!(!dir.path().join("gitconfig").exists());
    }
}
