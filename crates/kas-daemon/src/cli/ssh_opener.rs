//! Adapts the ssh forward from `kas-runtime` to the sidecar's transport port.

use kas_protocol::{ConnectPath, Transport};
use kas_remote::{DirectOpener, OpenedTransport, TransportError, TransportOpener};
use kas_runtime::{SshForward, SshForwardSpec};

/// Opens `Ssh` transports through `ssh -L` and everything else through [`DirectOpener`].
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct SshOpener {
    direct: DirectOpener,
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
        let spec = SshForwardSpec {
            target: target.clone(),
            port: *port,
            identity_file: identity_file.as_ref().map(Into::into),
            remote_port: *remote_port,
        };
        let forward = SshForward::open(&spec)
            .await
            .map_err(|err| TransportError(err.to_string()))?;
        let url = format!("ws://127.0.0.1:{}/ui", forward.local_port());
        Ok(OpenedTransport::new(url, ConnectPath::Ssh, forward))
    }
}
