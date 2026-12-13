//! Composition root library used by the `agent-space` binary and integration tests.
//!
//! Wires concrete adapters into [`as_app::Deps`], builds [`as_server::UiServer`], and exposes
//! `doctor` checks. Application crates stay free of binary-only glue.

#![allow(clippy::print_stdout, clippy::print_stderr)]

mod compose;
mod config;
mod doctor;
mod system;
mod tracing_init;

pub use compose::{ComposeOptions, Composed, compose, resolve_fake_binary};
pub use config::{Config, default_bind_addr, default_data_dir};
pub use doctor::{format_report, run_doctor};
pub use tracing_init::init_tracing;
