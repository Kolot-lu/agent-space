//! Deterministic onboarding: scan every repo and propose one settings changeset.

mod build;
mod files;
mod icon;
mod nested;
mod note;
mod rules_sync;
mod runs;
mod service;

pub use service::{Onboarding, OnboardingService};
