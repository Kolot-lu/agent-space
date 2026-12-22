//! GitHub and GitLab clients behind [`kas_app::ports::ForgeClient`].
//!
//! Both clients share one HTTP layer: https only, no redirects, a 20 s timeout,
//! `ETag` caching for reads, and one mapping from status codes to [`kas_app::AppError`].

#[macro_use]
mod macros;
mod errors;
mod github;
mod gitlab;
mod http;
mod text;

pub use github::GitHubClient;
pub use gitlab::GitLabClient;
