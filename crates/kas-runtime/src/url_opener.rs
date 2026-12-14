//! Opens https URLs with the platform browser handler (argv only, never a shell string).

use crate::RuntimeError;
use kas_app::{AppResult, UrlOpener};

/// Opens URLs via `open` (macOS), `xdg-open` (Linux) or `rundll32` (Windows).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemUrlOpener;

impl SystemUrlOpener {
    /// Creates a platform URL opener.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl UrlOpener for SystemUrlOpener {
    fn open(&self, url: &str) -> AppResult<()> {
        let status = open_command(url)
            .status()
            .map_err(|source| RuntimeError::io("open url", source))?;
        if status.success() {
            Ok(())
        } else {
            Err(RuntimeError::message(format!("url opener exited with {status}")).into())
        }
    }
}

fn open_command(url: &str) -> std::process::Command {
    #[cfg(target_os = "macos")]
    {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    }
    #[cfg(target_os = "linux")]
    {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    }
    #[cfg(windows)]
    {
        // rundll32 argv only — never `cmd /C start`, which re-parses `&`/`|`/`^` in the URL.
        let mut command = std::process::Command::new("rundll32.exe");
        command.args(["url.dll,FileProtocolHandler", url]);
        command
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = url;
        std::process::Command::new("false")
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::open_command;

    #[test]
    fn builds_argv_without_shell_string() {
        let command = open_command("https://cursor.com/login?x=1&y=2");
        let program = command.get_program().to_string_lossy();
        #[cfg(target_os = "macos")]
        assert_eq!(program, "open");
        #[cfg(target_os = "linux")]
        assert_eq!(program, "xdg-open");
        #[cfg(windows)]
        assert_eq!(program, "rundll32.exe");
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        #[cfg(windows)]
        {
            assert_eq!(
                args.first().map(String::as_str),
                Some("url.dll,FileProtocolHandler")
            );
            assert_eq!(
                args.get(1).map(String::as_str),
                Some("https://cursor.com/login?x=1&y=2")
            );
        }
        #[cfg(not(windows))]
        assert!(
            args.iter()
                .any(|arg| arg == "https://cursor.com/login?x=1&y=2")
        );
    }
}
