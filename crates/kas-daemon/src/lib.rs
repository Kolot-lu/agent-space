//! Composition root library used by the `kas` binary and integration tests.
//!
//! Wires concrete adapters into [`kas_app::Deps`], builds [`kas_server::UiServer`], and exposes
//! `doctor` checks. Application crates stay free of binary-only glue.

#![allow(clippy::print_stdout, clippy::print_stderr)]

mod compose;
mod config;
mod doctor;
mod migrate;
mod system;
mod tracing_init;

pub use compose::{ComposeOptions, Composed, compose, resolve_fake_binary};
pub use config::{Config, default_bind_addr, default_data_dir};
pub use doctor::{format_report, run_doctor};
pub use migrate::migrate_legacy_data_dir;
pub use tracing_init::init_tracing;
