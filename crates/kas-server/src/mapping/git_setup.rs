//! Git setup DTOs.

use kas_app::ports::{GitInstall, GitSetup};
use kas_protocol::{GitInstallDto, GitSetupDto};

/// Maps the application git setup onto the wire DTO.
#[must_use]
pub(crate) fn git_setup(setup: &GitSetup) -> GitSetupDto {
    GitSetupDto {
        installed: setup.installed,
        version: setup.version.clone(),
        name: setup.name.clone(),
        email: setup.email.clone(),
        install: match &setup.install {
            GitInstall::Installer => GitInstallDto::Installer,
            GitInstall::Winget => GitInstallDto::Winget,
            GitInstall::Command(text) => GitInstallDto::Command { text: text.clone() },
        },
    }
}
