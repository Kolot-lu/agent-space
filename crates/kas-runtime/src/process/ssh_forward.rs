//! An `ssh -N -L` port forward held as a supervised child process.

use super::ProcessRunner;
use super::child::ChildHandle;
use super::runner::StdioKind;
use crate::RuntimeError;
use std::ffi::OsStr;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Instant;

const READY_TIMEOUT: Duration = Duration::from_secs(20);
const READY_POLL: Duration = Duration::from_millis(50);
const STDERR_TAIL: usize = 4;

/// Where the forward goes. Knows nothing about devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshForwardSpec {
    /// `user@host` or an ssh config alias.
    pub target: String,
    /// SSH port when not the default.
    pub port: Option<u16>,
    /// Private key file for `-i`.
    pub identity_file: Option<PathBuf>,
    /// Port on the remote machine's loopback to forward to.
    pub remote_port: u16,
    /// `ControlPath` template (ssh expands `%C`). When set the tunnel is also a multiplexing
    /// master, so more forwards can be added to it later with `ssh -O forward`.
    pub control_path: Option<String>,
}

impl SshForwardSpec {
    /// Builds the ssh arguments for a local forward on `local_port`.
    ///
    /// Keys or an agent only: `BatchMode=yes` forbids password prompts.
    ///
    /// # Errors
    /// Fails when the target could be read by ssh as an option or is empty.
    pub fn args(&self, local_port: u16) -> Result<Vec<String>, RuntimeError> {
        check_target(&self.target)?;
        let mut args: Vec<String> = vec![
            "-N".into(),
            "-L".into(),
            format!("127.0.0.1:{local_port}:127.0.0.1:{}", self.remote_port),
            "-o".into(),
            "BatchMode=yes".into(),
            "-o".into(),
            "ExitOnForwardFailure=yes".into(),
            "-o".into(),
            "ServerAliveInterval=15".into(),
        ];
        if let Some(control) = &self.control_path {
            args.extend([
                "-o".into(),
                "ControlMaster=auto".into(),
                "-o".into(),
                format!("ControlPath={control}"),
                "-o".into(),
                "ControlPersist=no".into(),
            ]);
        }
        if let Some(port) = self.port {
            args.extend(["-p".into(), port.to_string()]);
        }
        if let Some(identity) = &self.identity_file {
            args.extend(["-i".into(), identity.to_string_lossy().into_owned()]);
        }
        args.push(self.target.clone());
        Ok(args)
    }
}

fn check_target(target: &str) -> Result<(), RuntimeError> {
    let bad = target.is_empty()
        || target.starts_with('-')
        || target.chars().any(|c| c.is_whitespace() || c.is_control());
    if bad {
        return Err(RuntimeError::message(
            "ssh target must look like user@host without spaces or a leading dash",
        ));
    }
    Ok(())
}

/// A running forward from `127.0.0.1:<local_port>` to the remote loopback.
///
/// Dropping it kills the ssh process; [`SshForward::close`] also reaps the process group.
pub struct SshForward {
    child: ChildHandle,
    local_port: u16,
}

impl SshForward {
    /// Starts `ssh` and waits until the local port accepts connections.
    ///
    /// # Errors
    /// Fails when ssh cannot start, exits early (the message carries its last stderr lines)
    /// or the port does not open in time.
    pub async fn open(spec: &SshForwardSpec) -> Result<Self, RuntimeError> {
        Self::open_program("ssh", spec).await
    }

    /// Like [`SshForward::open`] with another ssh binary (a full path, or a stand-in in tests).
    ///
    /// # Errors
    /// See [`SshForward::open`].
    pub async fn open_program(
        program: impl AsRef<OsStr>,
        spec: &SshForwardSpec,
    ) -> Result<Self, RuntimeError> {
        Self::open_on(program, spec, pick_port().await?).await
    }

    /// Like [`SshForward::open_program`] on a local port the caller already chose.
    ///
    /// # Errors
    /// See [`SshForward::open`].
    pub async fn open_on(
        program: impl AsRef<OsStr>,
        spec: &SshForwardSpec,
        local_port: u16,
    ) -> Result<Self, RuntimeError> {
        let args = spec.args(local_port)?;
        let child = ProcessRunner::new()
            .spawn(program, &args, &std::env::temp_dir(), &[])
            .await?;
        let forward = Self { child, local_port };
        forward.wait_ready().await?;
        Ok(forward)
    }

    /// Local port that reaches the remote daemon.
    #[must_use]
    pub const fn local_port(&self) -> u16 {
        self.local_port
    }

    /// Process id of the ssh child.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.child.pid()
    }

    /// Kills ssh and its process group.
    pub async fn close(self) {
        let _ = self.child.kill_tree().await;
    }

    async fn wait_ready(&self) -> Result<(), RuntimeError> {
        let deadline = Instant::now() + READY_TIMEOUT;
        let mut tail: Vec<String> = Vec::new();
        loop {
            if TcpStream::connect((Ipv4Addr::LOCALHOST, self.local_port))
                .await
                .is_ok()
            {
                return Ok(());
            }
            tokio::select! {
                line = self.child.next_line() => match line {
                    Some(line) if line.stream == StdioKind::Stderr => {
                        tail.push(line.text);
                        if tail.len() > STDERR_TAIL {
                            tail.remove(0);
                        }
                    }
                    Some(_) => {}
                    None => return Err(early_exit(&tail)),
                },
                () = tokio::time::sleep(READY_POLL) => {}
            }
            if Instant::now() >= deadline {
                return Err(RuntimeError::message(
                    "ssh did not open the forward in time",
                ));
            }
        }
    }
}

async fn pick_port() -> Result<u16, RuntimeError> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(|source| RuntimeError::io("reserve a local port", source))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|source| RuntimeError::io("read the local port", source))
}

fn early_exit(tail: &[String]) -> RuntimeError {
    let detail = tail.join("; ");
    let needs_keys = tail.iter().any(|line| {
        line.contains("Permission denied")
            || line.contains("publickey")
            || line.contains("password")
    });
    let hint = if tail.iter().any(|line| line.contains("has changed")) {
        " The server's key differs from the saved one: make sure it is the right server before you \
         replace the key."
    } else if tail
        .iter()
        .any(|line| line.contains("Host key verification failed"))
    {
        " This server is not known to ssh yet: connect to it once with ssh in a terminal, confirm \
         its key, then try again."
    } else if needs_keys {
        " Password prompts are disabled: ssh needs a key or a running ssh agent."
    } else {
        ""
    };
    RuntimeError::message(format!(
        "ssh exited before the forward opened: {detail}.{hint}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> SshForwardSpec {
        SshForwardSpec {
            target: "user@example.invalid".into(),
            port: None,
            identity_file: None,
            remote_port: 7420,
            control_path: None,
        }
    }

    #[test]
    fn the_master_options_follow_the_keepalive_and_precede_the_target() {
        let master = SshForwardSpec {
            control_path: Some("/run/kas/cm-%C".into()),
            ..spec()
        };
        let args = master.args(41000).expect("args");
        assert_eq!(
            args[9..],
            [
                "-o",
                "ControlMaster=auto",
                "-o",
                "ControlPath=/run/kas/cm-%C",
                "-o",
                "ControlPersist=no",
                "user@example.invalid",
            ]
        );
    }

    #[test]
    fn argv_matches_the_contract_exactly() {
        let args = spec().args(41000).expect("args");
        assert_eq!(
            args,
            [
                "-N",
                "-L",
                "127.0.0.1:41000:127.0.0.1:7420",
                "-o",
                "BatchMode=yes",
                "-o",
                "ExitOnForwardFailure=yes",
                "-o",
                "ServerAliveInterval=15",
                "user@example.invalid",
            ]
        );
    }

    #[test]
    fn port_and_identity_come_before_the_target() {
        let full = SshForwardSpec {
            port: Some(2222),
            identity_file: Some(PathBuf::from("id_ed25519")),
            ..spec()
        };
        let args = full.args(41000).expect("args");
        let tail: Vec<&str> = args[9..].iter().map(String::as_str).collect();
        assert_eq!(
            tail,
            ["-p", "2222", "-i", "id_ed25519", "user@example.invalid"]
        );
    }

    #[test]
    fn targets_that_could_be_options_are_refused() {
        for target in ["", "-oProxyCommand=x", "a b", "user@host\n"] {
            let bad = SshForwardSpec {
                target: target.into(),
                ..spec()
            };
            assert!(bad.args(1).is_err(), "{target:?}");
        }
    }

    #[test]
    fn early_exit_explains_missing_keys() {
        let err = early_exit(&["user@host: Permission denied (publickey).".into()]);
        assert!(err.to_string().contains("key or a running ssh agent"));
    }

    #[test]
    fn early_exit_explains_an_unknown_server() {
        let err = early_exit(&["Host key verification failed.".into()]).to_string();
        assert!(err.contains("connect to it once"), "{err}");
    }

    #[test]
    fn early_exit_never_suggests_accepting_a_changed_server_key() {
        let err = early_exit(&[
            "Host key for example.invalid has changed and you have requested strict checking."
                .into(),
            "Host key verification failed.".into(),
        ])
        .to_string();
        assert!(err.contains("make sure it is the right server"), "{err}");
        assert!(!err.contains("connect to it once"), "{err}");
    }
}
