//! Secret metadata and vault values the user gives agents for local work.

mod audit;
mod checks;
mod pending;
mod presence;
mod redact_repos;
mod redaction;
mod repo_pick;
mod resolve;
mod service;
mod types;

pub use redact_repos::{
    RedactingEventLog, RedactingFeedRepo, RedactingMemoryRepo, RedactingReportRepo,
};
pub use redaction::SecretRedaction;
pub(crate) use redaction::{mask_owned, mask_project_text, mask_record, mask_report};
pub use resolve::{ResolvedSecrets, SecretOutcome, SecretRequest};
pub use service::SecretsService;
pub use types::NewSecret;
