//! Observation of listening TCP sockets and the process table for Preview.

mod listening;
mod processes;

pub use listening::OsListeningPorts;
pub use processes::SysinfoProcessInfo;
