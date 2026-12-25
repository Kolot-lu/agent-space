//! Secrets service, repo suite and leak checks on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod audit;
mod crud;
mod cwd_repo;
mod leaks;
mod presence;
mod redaction;
mod redaction_invalidation;
mod redaction_locked;
mod resolve;
mod scope;
mod support;
