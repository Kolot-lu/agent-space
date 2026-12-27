//! Forwards over ssh. The daemon never sees these connections, so the sidecar asks the device
//! what its agents serve and refuses anything else before ssh is told to forward.

use super::bind::bind_local;
use super::tunnel::{ForwardAuth, ForwardError, ForwardRequest, ForwardTransport, OpenedForward};
use crate::connect::session::{Ws, open_device, request};
use kas_protocol::{
    Command, CommandOutput, DevicePermission, ForwardStatus, Outcome, PreviewServerDto,
    ServerKindDto, ServerStateDto,
};
use std::sync::Arc;
use std::time::Duration;

const LIST_TIMEOUT: Duration = Duration::from_secs(15);
/// Ports below this are never forwarded.
const FIRST_UNPRIVILEGED_PORT: u16 = 1024;

/// Adds and removes port forwards on a device's ssh connection. Implemented over `ssh` by
/// `kas-daemon`; tests use a recording fake.
#[async_trait::async_trait]
pub trait SshPortForwarder: Send + Sync {
    /// Forwards `127.0.0.1:<local_port>` to the device's loopback `<remote_port>`.
    ///
    /// # Errors
    /// The reason ssh refused, safe to show.
    async fn add(&self, local_port: u16, remote_port: u16) -> Result<(), String>;

    /// Stops that forward. Fire and forget, so it can run from a destructor.
    fn cancel(&self, local_port: u16, remote_port: u16);
}

/// Forwarding for a device reached over ssh.
pub struct SshForwards {
    ui_url: String,
    daemon_port: u16,
    ports: Arc<dyn SshPortForwarder>,
}

impl SshForwards {
    /// `ui_url` is the device's `/ui` address through the ssh tunnel and `daemon_port` the
    /// device's own port, which is never forwarded.
    #[must_use]
    pub fn new(ui_url: &str, daemon_port: u16, ports: Arc<dyn SshPortForwarder>) -> Self {
        Self {
            ui_url: ui_url.to_owned(),
            daemon_port,
            ports,
        }
    }

    async fn check(&self, auth: &ForwardAuth, port: u16) -> Result<(), ForwardError> {
        if port < FIRST_UNPRIVILEGED_PORT || port == self.daemon_port {
            return Err(ForwardError::Refused(ForwardStatus::Refused));
        }
        let down = |reason: String| ForwardError::Unreachable(reason);
        let mut conn = open_device(&self.ui_url, &auth.keys, auth.pinned)
            .await
            .map_err(|err| down(err.to_string()))?;
        if conn.permission == Some(DevicePermission::ViewOnly) {
            return Err(ForwardError::Refused(ForwardStatus::Refused));
        }
        let served = tokio::time::timeout(LIST_TIMEOUT, serves(&mut conn.ws, port))
            .await
            .map_err(|_| down("the device did not answer in time".into()))??;
        if served {
            Ok(())
        } else {
            Err(ForwardError::Refused(ForwardStatus::NotListed))
        }
    }
}

#[async_trait::async_trait]
impl ForwardTransport for SshForwards {
    async fn open(&self, request: ForwardRequest) -> Result<OpenedForward, ForwardError> {
        self.check(&request.auth, request.port).await?;
        let listener = bind_local(request.local_port, request.port, &request.avoid).await?;
        let local_port = listener
            .local_addr()
            .map_err(|err| ForwardError::LocalPort(err.to_string()))?
            .port();
        // ssh binds the port itself, so ours is released first.
        drop(listener);
        self.ports
            .add(local_port, request.port)
            .await
            .map_err(ForwardError::Unreachable)?;
        let guard = Cancel {
            ports: Arc::clone(&self.ports),
            local_port,
            remote_port: request.port,
        };
        Ok(OpenedForward::new(local_port, guard))
    }
}

/// Cancels the ssh forward when the manager drops the forward.
struct Cancel {
    ports: Arc<dyn SshPortForwarder>,
    local_port: u16,
    remote_port: u16,
}

impl Drop for Cancel {
    fn drop(&mut self) {
        self.ports.cancel(self.local_port, self.remote_port);
    }
}

/// Whether some agent of the device has an `Up` server on `port` that is not a database.
async fn serves(ws: &mut Ws, port: u16) -> Result<bool, ForwardError> {
    let CommandOutput::Projects { projects } = ask(ws, Command::ListProjects).await? else {
        return Ok(false);
    };
    for project in projects {
        let CommandOutput::Agents { agents } = ask(
            ws,
            Command::ListAgents {
                project: project.id,
                include_removed: false,
            },
        )
        .await?
        else {
            continue;
        };
        for agent in agents {
            let listing = ask(ws, Command::ListPreviewServers { agent: agent.id }).await?;
            if let CommandOutput::PreviewServers { servers } = listing
                && servers.iter().any(|server| forwardable(server, port))
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn forwardable(server: &PreviewServerDto, port: u16) -> bool {
    server.port == port
        && server.state == ServerStateDto::Up
        && server.kind != ServerKindDto::Database
}

async fn ask(ws: &mut Ws, command: Command) -> Result<CommandOutput, ForwardError> {
    match request(ws, command).await {
        Ok(Outcome::Success { output }) => Ok(output),
        Ok(Outcome::Failure { error }) => Err(ForwardError::Unreachable(error.message)),
        Err(err) => Err(ForwardError::Unreachable(err.to_string())),
    }
}
