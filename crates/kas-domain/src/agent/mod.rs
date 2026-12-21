//! Agent aggregate and related enums.

mod aggregate;
mod kinds;
mod status;
mod workspace;

#[cfg(test)]
mod tests;

pub use aggregate::Agent;
pub use kinds::{AgentKind, PermissionMode};
pub use status::{AgentCommand, AgentStatus};
pub use workspace::{AgentWorkspace, RepoCheckout};
