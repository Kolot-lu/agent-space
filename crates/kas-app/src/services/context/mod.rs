//! Task context packs: [`ContextService::build`] fills a budgeted [`kas_domain::ContextPack`].

mod budget_hint;
mod code;
mod deliver;
mod overview;
mod plan;
mod relevance;
mod repos;
mod safety;
mod secrets;
mod sections;
mod service;
mod skills;
mod state_block;
mod state_text;
mod text;

pub use service::ContextService;
pub use state_block::STATE_BUDGET;
