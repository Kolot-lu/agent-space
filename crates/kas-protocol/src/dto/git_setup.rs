//! Git setup DTOs: is git installed, who commits, and how to install it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How git can be installed on this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GitInstallDto {
    /// macOS: Apple's developer tools installer opens.
    Installer,
    /// Windows: the app installs git with winget.
    Winget,
    /// Linux: the user runs this command in a terminal.
    Command {
        /// Shell command to copy.
        text: String,
    },
}

/// Git on this device and the global commit identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GitSetupDto {
    /// Whether `git` runs.
    pub installed: bool,
    /// Reported version, if installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// Global `user.name`, if set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// Global `user.email`, if set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub email: Option<String>,
    /// The install route for this operating system.
    pub install: GitInstallDto,
}
