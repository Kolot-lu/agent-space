//! GitHub / GitLab integration: polling, issue import, pull requests, fix tasks and merge.

mod approve;
mod approve_fix;
mod approve_pr;
mod ci;
mod context;
mod cycle;
mod fix;
mod issues;
mod merge;
mod persist;
mod poller;
mod prs;
mod quote;
mod service;
mod settings;
mod threads;
mod view;

pub(crate) use approve::ForgeApproval;
pub use poller::next_wait;
pub use service::{ForgeClients, ForgeService};
