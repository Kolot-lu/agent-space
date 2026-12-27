//! The only way the tooling starts a real `kas` binary for a test.

use std::path::Path;
use std::process::Command;

/// Variables a test daemon must not inherit from the shell that runs the suite.
const INHERITED: [&str; 3] = ["KAS_DEV_ISOLATED", "KAS_SUPERVISED", "KAS_UI_TOKEN"];

/// A command for the test build at `exe`. It keeps secrets in a file inside its data dir, so it
/// never opens the user's OS keychain.
pub(crate) fn command(exe: &Path) -> Command {
    let mut command = Command::new(exe);
    command.env("KAS_SECRETS_BACKEND", "file");
    for name in INHERITED {
        command.env_remove(name);
    }
    command
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    #[test]
    fn a_test_daemon_never_opens_the_keychain() {
        let command = super::command(Path::new("kas"));
        let backend = command
            .get_envs()
            .find(|(name, _)| *name == OsStr::new("KAS_SECRETS_BACKEND"));
        assert_eq!(
            backend.and_then(|(_, value)| value),
            Some(OsStr::new("file"))
        );
    }

    #[test]
    fn the_update_suite_starts_no_binary_around_this_helper() {
        let sources = [
            include_str!("update_e2e/archive.rs"),
            include_str!("update_e2e/build.rs"),
            include_str!("update_e2e/feed.rs"),
            include_str!("update_e2e/mod.rs"),
            include_str!("update_e2e/proc.rs"),
            include_str!("update_e2e/refusals.rs"),
            include_str!("update_e2e/scenarios.rs"),
        ];
        for line in sources.iter().flat_map(|source| source.lines()) {
            let allowed = line.contains("current_exe") || line.contains("\"powershell\"");
            assert!(!line.contains("Command::new(") || allowed, "{line}");
        }
    }
}
