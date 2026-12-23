//! Adapts the ssh forward from `kas-runtime` to the sidecar's transport port.

use kas_protocol::{ConnectPath, Transport};
use kas_remote::{
    DirectOpener, OpenedTransport, SshForwards, SshPortForwarder, TransportError, TransportOpener,
};
use kas_runtime::{SshForward, SshForwardSet, SshForwardSpec, control_path_template};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

/// Opens `Ssh` transports through `ssh -L` and everything else through [`DirectOpener`].
///
/// The ssh tunnel is also a multiplexing master, so preview servers can be forwarded over the
/// same connection later.
#[derive(Debug, Clone)]
pub(crate) struct SshOpener {
    direct: DirectOpener,
    program: OsString,
    control_dir: PathBuf,
}

impl SshOpener {
    /// `control_dir` holds the ssh control sockets.
    pub(crate) fn new(control_dir: PathBuf) -> Self {
        Self::with_program("ssh", control_dir)
    }

    /// Like [`SshOpener::new`] with another ssh binary (a stand-in in tests).
    pub(crate) fn with_program(program: impl Into<OsString>, control_dir: PathBuf) -> Self {
        Self {
            direct: DirectOpener,
            program: program.into(),
            control_dir,
        }
    }
}

/// Lets the sidecar's ssh transport drive a [`SshForwardSet`].
struct RuntimeForwards(SshForwardSet);

#[async_trait::async_trait]
impl SshPortForwarder for RuntimeForwards {
    async fn add(&self, local_port: u16, remote_port: u16) -> Result<(), String> {
        self.0
            .add(local_port, remote_port)
            .await
            .map_err(|err| err.to_string())
    }

    fn cancel(&self, local_port: u16, remote_port: u16) {
        self.0.cancel(local_port, remote_port);
    }
}

#[async_trait::async_trait]
impl TransportOpener for SshOpener {
    async fn open(&self, transport: &Transport) -> Result<OpenedTransport, TransportError> {
        let Transport::Ssh {
            target,
            port,
            identity_file,
            remote_port,
        } = transport
        else {
            return self.direct.open(transport).await;
        };
        let failed = |err: kas_runtime::RuntimeError| TransportError(err.to_string());
        let spec = SshForwardSpec {
            target: target.clone(),
            port: *port,
            identity_file: identity_file.as_ref().map(Into::into),
            remote_port: *remote_port,
            control_path: control_path_template(&self.control_dir).map_err(failed)?,
        };
        let forward = SshForward::open_program(&self.program, &spec)
            .await
            .map_err(failed)?;
        let url = format!("ws://127.0.0.1:{}/ui", forward.local_port());
        let set = SshForwardSet::with_program(&self.program, spec);
        let forwarder = SshForwards::new(&url, *remote_port, Arc::new(RuntimeForwards(set)));
        Ok(
            OpenedTransport::new(url, ConnectPath::Ssh, forward)
                .with_forwarder(Arc::new(forwarder)),
        )
    }
}

#[cfg(all(test, unix))]
mod tests;
