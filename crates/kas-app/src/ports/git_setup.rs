//! Port for the device's git: is it installed, who commits, how to install it.

use crate::{AppError, AppResult};

/// How git can be installed on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitInstall {
    /// macOS: Apple's developer tools installer.
    Installer,
    /// Windows: `winget`.
    Winget,
    /// Linux: a command for the user to run in a terminal.
    Command(String),
}

/// Git on this device and the global commit identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitSetup {
    /// Whether `git` runs.
    pub installed: bool,
    /// Reported version.
    pub version: Option<String>,
    /// Global `user.name`.
    pub name: Option<String>,
    /// Global `user.email`.
    pub email: Option<String>,
    /// The install route for this operating system.
    pub install: GitInstall,
}

/// Reads and changes the device's git setup.
#[async_trait::async_trait]
pub trait GitSetupPort: Send + Sync {
    /// Detects git and reads the global identity.
    ///
    /// # Errors
    /// Runtime failures reading the git configuration.
    async fn read(&self) -> AppResult<GitSetup>;

    /// Starts installing git: macOS opens Apple's installer and returns at once, Windows
    /// waits for `winget`, Linux changes nothing (the setup carries the command to copy).
    ///
    /// # Errors
    /// Runtime failures starting the installer.
    async fn install(&self) -> AppResult<GitSetup>;

    /// Saves the global `user.name` and `user.email` after [`validate_identity`].
    ///
    /// # Errors
    /// Validation for an empty name or an email without `@`; runtime failures from git.
    async fn set_identity(&self, name: &str, email: &str) -> AppResult<GitSetup>;
}

/// Trims and checks a commit identity: a name, and an email containing `@`.
///
/// # Errors
/// [`AppError::Validation`] naming the field that is wrong.
pub fn validate_identity(name: &str, email: &str) -> AppResult<(String, String)> {
    let name = name.trim();
    let email = email.trim();
    if name.is_empty() {
        return Err(AppError::Validation("enter your name".to_owned()));
    }
    let valid_email = email
        .split_once('@')
        .is_some_and(|(user, host)| !user.is_empty() && !host.is_empty());
    if !valid_email || email.contains(char::is_whitespace) {
        return Err(AppError::Validation(
            "enter an email address like name@example.com".to_owned(),
        ));
    }
    Ok((name.to_owned(), email.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_accepts_a_valid_identity() {
        let (name, email) = validate_identity("  Dev ", " dev@example.com ").unwrap();
        assert_eq!((name.as_str(), email.as_str()), ("Dev", "dev@example.com"));
    }

    #[test]
    fn rejects_empty_name_and_bad_email() {
        for (name, email) in [
            ("", "dev@example.com"),
            ("  ", "dev@example.com"),
            ("Dev", ""),
            ("Dev", "dev"),
            ("Dev", "@example.com"),
            ("Dev", "dev@"),
            ("Dev", "d ev@example.com"),
        ] {
            assert!(
                matches!(validate_identity(name, email), Err(AppError::Validation(_))),
                "{name:?} {email:?}"
            );
        }
    }
}
