//! Deterministic onboarding: scan every repo and propose one settings changeset.

mod build;
mod files;
mod service;

pub use service::{Onboarding, OnboardingService};
