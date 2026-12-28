//! The sidecar behind `kas connect`: device registry, links, `/control` and the `/ui` proxy.

mod backoff;
mod control;
mod direct;
mod error;
mod files;
mod forward;
mod iroh_opener;
mod iroh_target;
mod link;
mod maintenance;
mod proxy;
mod registry;
mod server;
mod session;
mod status;
mod store;
mod transport;

pub use direct::DirectOpener;
pub use error::{ConnectError, LinkError};
pub use files::load_or_create_token;
pub use forward::{
    ForwardAuth, ForwardError, ForwardRequest, ForwardTransport, OpenedForward, SshForwards,
    SshPortForwarder, Tunnel,
};
pub use iroh_opener::IrohOpener;
pub use server::{DEFAULT_LISTEN, Sidecar, SidecarOptions};
pub use transport::{OpenedTransport, TransportError, TransportOpener};
