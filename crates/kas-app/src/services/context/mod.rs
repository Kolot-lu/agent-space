//! Task context packs: [`ContextService::build`] fills a budgeted [`kas_domain::ContextPack`].

mod plan;
mod sections;
mod service;
mod text;

pub use service::ContextService;
