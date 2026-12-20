//! Project rules: propose, activate, select for a task and keep search chunks current.

mod notify;
mod query;
mod service;
mod types;
mod write;

pub use service::RulesService;
pub use types::{RuleFilter, RuleInput, RuleView};
