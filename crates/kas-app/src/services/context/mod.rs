//! Task context packs: [`ContextService::build`] fills a budgeted [`kas_domain::ContextPack`].

mod budget_hint;
mod deliver;
mod plan;
mod repos;
mod secrets;
mod sections;
mod service;
mod skills;
mod state_block;
mod state_text;
mod text;

pub use service::ContextService;
pub use state_block::STATE_BUDGET;
