//! The sidecar behind `kas connect`: device registry, links, `/control` and the `/ui` proxy.

mod backoff;
mod control;
mod direct;
mod error;
mod files;
mod iroh_opener;
mod iroh_target;
mod link;
mod proxy;
mod registry;
mod server;
mod session;
mod status;
mod store;
mod transport;

pub use direct::DirectOpener;
pub use error::{ConnectError, LinkError};
pub use iroh_opener::IrohOpener;
pub use server::{DEFAULT_LISTEN, Sidecar, SidecarOptions};
pub use transport::{OpenedTransport, TransportError, TransportOpener};
