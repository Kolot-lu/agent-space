//! The PATH of the user's login shell, for a daemon that an app started.
//!
//! An app opened from Finder, the Dock or a Linux launcher gets the system's short PATH, so the
//! tools the user installed would look missing to the daemon and to everything it starts.

use crate::process::signal_group;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt as _;
use tokio::process::Command;

/// Longest wait for the shell and its startup files.
pub const LOGIN_PATH_TIMEOUT: Duration = Duration::from_secs(5);

/// Markers around the value: startup files may print anything before and after it.
const BEGIN: &str = "__KAS_PATH_BEGIN__";
const END: &str = "__KAS_PATH_END__";
/// Run by `/bin/sh`, so zsh, bash and fish all hand over the same colon-separated value.
const PRINT_PATH: &str = r#"/bin/sh -c 'printf "__KAS_PATH_BEGIN__%s__KAS_PATH_END__" "$PATH"'"#;
/// Most output read from the shell before giving up.
const OUTPUT_LIMIT: usize = 1024 * 1024;

/// The PATH to start the daemon with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginPath {
    /// The login shell's folders first, then the missing ones of the current PATH.
    pub path: OsString,
    /// Why the login shell's PATH could not be read; `path` is then the current one plus the
    /// usual tool folders that exist. Never holds a variable's value.
    pub warning: Option<String>,
    /// The login shell that was asked (`$SHELL`, else the account's), for a child's `SHELL`.
    pub shell: Option<PathBuf>,
}

/// Asks the login shell for its PATH and merges it with `current`.
///
/// `shell` is `$SHELL`; without it the account's shell is looked up. The shell runs in a process
/// group of its own with stdin closed, and the whole group is ended before this returns.
pub async fn login_path(
    shell: Option<PathBuf>,
    current: Option<&OsStr>,
    home: Option<&Path>,
    timeout: Duration,
) -> LoginPath {
    let current = current.unwrap_or_default();
    let shell = shell.filter(|shell| !shell.as_os_str().is_empty());
    let shell = match shell {
        Some(shell) => Some(shell),
        None => account_shell(timeout).await,
    };
    let asked = match &shell {
        Some(shell) => ask(shell, home, timeout).await,
        None => Err("the account's login shell is not known".to_owned()),
    };
    match asked {
        Ok(found) => LoginPath {
            path: merge(OsStr::new(&found), std::env::split_paths(current)),
            warning: None,
            shell,
        },
        Err(reason) => LoginPath {
            path: merge(current, usual_folders(home)),
            warning: Some(reason),
            shell,
        },
    }
}

async fn ask(shell: &Path, home: Option<&Path>, timeout: Duration) -> Result<String, String> {
    let mut command = Command::new(shell);
    // Interactive as well: version managers are often set up in `.zshrc` or `.bashrc` only.
    command.args(["-i", "-l", "-c", PRINT_PATH]);
    if let Some(home) = home {
        command.current_dir(home);
    }
    read_until(command, timeout, between_markers).await
}

/// Runs `command` in its own process group until `find` accepts its output, then ends the group.
/// Does not wait for the output to close: a background child of a startup file may hold it.
async fn read_until(
    mut command: Command,
    timeout: Duration,
    find: fn(&[u8]) -> Option<String>,
) -> Result<String, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start the shell ({error})"))?;
    let group = child.id();
    let stdout = child.stdout.take();
    let read = async {
        let mut stdout = stdout?;
        let mut output = Vec::new();
        let mut chunk = [0_u8; 4096];
        while output.len() < OUTPUT_LIMIT {
            let count = stdout.read(&mut chunk).await.ok()?;
            if count == 0 {
                break;
            }
            output.extend_from_slice(&chunk[..count]);
            if let Some(found) = find(&output) {
                return Some(found);
            }
        }
        None
    };
    let found = tokio::time::timeout(timeout, read).await;
    // Before reaping: the group id cannot be taken by another process until then. No soft
    // signal first, because interactive shells ignore SIGTERM.
    if let Some(group) = group {
        let _ = signal_group(group, "KILL").await;
    }
    let _ = child.wait().await;
    match found {
        Ok(Some(found)) => Ok(found),
        Ok(None) => Err("the shell printed no PATH".to_owned()),
        Err(_) => Err(format!(
            "the shell did not answer within {}s",
            timeout.as_secs()
        )),
    }
}

fn between_markers(output: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(output);
    let (before, _) = text.rsplit_once(END)?;
    let (_, value) = before.rsplit_once(BEGIN)?;
    (!value.is_empty()).then(|| value.to_owned())
}

/// The name of the account this process runs as, asked of the system without FFI: an app opened
/// from Finder may start programs with neither `USER` nor `LOGNAME` set.
pub async fn account_name(timeout: Duration) -> Option<String> {
    let mut command = Command::new("/usr/bin/id");
    command.arg("-un");
    match read_until(command, timeout, first_line).await {
        Ok(name) => Some(name),
        Err(_) => std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .ok()
            .filter(|name| !name.is_empty()),
    }
}

/// The first complete, non-empty line.
fn first_line(output: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(output);
    let line = text.split_once('\n')?.0.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// The shell of the user's account, asked of the system without FFI.
async fn account_shell(timeout: Duration) -> Option<PathBuf> {
    let user = account_name(timeout).await?;
    let mut command;
    if cfg!(target_os = "macos") {
        command = Command::new("/usr/bin/dscl");
        command.args([".", "-read", &format!("/Users/{user}"), "UserShell"]);
    } else {
        command = Command::new("getent");
        command.args(["passwd", &user]);
    }
    read_until(command, timeout, account_shell_line)
        .await
        .ok()
        .map(PathBuf::from)
}

/// The shell in a `dscl` (`UserShell: /bin/zsh`) or `getent` (`name:…:/bin/zsh`) line.
fn account_shell_line(output: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(output);
    let line = text.split_once('\n')?.0;
    let shell = line.rsplit_once(':')?.1.trim();
    shell.starts_with('/').then(|| shell.to_owned())
}

/// Where developer tools usually live, as far as the folders exist.
fn usual_folders(home: Option<&Path>) -> Vec<PathBuf> {
    let in_home = home
        .into_iter()
        .flat_map(|home| [home.join(".local/bin"), home.join(".cargo/bin")]);
    in_home
        .chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from))
        .filter(|folder| folder.is_dir())
        .collect()
}

/// The folders of `first` in its order, then those of `rest` it does not have.
fn merge(first: &OsStr, rest: impl IntoIterator<Item = PathBuf>) -> OsString {
    let mut seen = HashSet::new();
    let folders: Vec<PathBuf> = std::env::split_paths(first)
        .chain(rest)
        .filter(|folder| !folder.as_os_str().is_empty() && seen.insert(folder.clone()))
        .collect();
    std::env::join_paths(folders).unwrap_or_else(|_| first.to_owned())
}

#[cfg(test)]
#[path = "login_path_tests.rs"]
mod tests;
