//! Deterministic onboarding: scan every repo and propose one settings changeset.

mod build;
mod files;
mod icon;
mod note;
mod rules_sync;
mod runs;
mod secrets_offer;
mod service;

pub use service::{Onboarding, OnboardingService};
