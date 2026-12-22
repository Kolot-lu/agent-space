//! Task context packs: [`ContextService::build`] fills a budgeted [`kas_domain::ContextPack`].

mod budget_hint;
mod deliver;
mod plan;
mod repos;
mod secrets;
mod sections;
mod service;
mod skills;
mod text;

pub use service::ContextService;
