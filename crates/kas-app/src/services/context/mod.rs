//! Task context packs: [`ContextService::build`] fills a budgeted [`kas_domain::ContextPack`].

mod deliver;
mod plan;
mod secrets;
mod sections;
mod service;
mod skills;
mod text;

pub use service::ContextService;
