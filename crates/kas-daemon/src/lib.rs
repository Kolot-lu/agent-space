//! Composition root library used by the `kas` binary and integration tests.
//!
//! Wires concrete adapters into [`kas_app::Deps`], builds [`kas_server::UiServer`], and exposes
//! `doctor` checks. Application crates stay free of binary-only glue.

#![allow(clippy::print_stdout, clippy::print_stderr)]

mod cli;
mod compose;
mod config;
mod doctor;
mod doctor_env;
mod doctor_secrets;
mod doctor_storage;
#[cfg(test)]
mod doctor_tests;
mod embed_jobs;
mod fake_binary;
mod identity;
mod memory_jobs;
mod memory_settings;
mod migrate;
mod model_catalog_jobs;
mod overlap_jobs;
mod plan_index_jobs;
mod semantic_search;
mod storage_jobs;
mod summary_jobs;
mod system;
mod tracing_init;

pub use cli::{
    BackupCliArgs, ExecArgs, PairCliArgs, PanicCliArgs, run_backup_list, run_backup_restore,
    run_exec, run_exec_io, run_pair, run_pair_io, run_panic_cli, run_panic_cli_io,
};
pub use compose::{ComposeOptions, Composed, SchemaTooNewError, compose};
pub use config::{Config, default_bind_addr, default_data_dir};
pub use doctor::{format_report, run_doctor, run_doctor_cli};
pub use fake_binary::resolve_fake_binary;
pub use identity::{
    ExeMeta, current_exe_meta, exe_meta_from_path, format_build_identity, git_label,
    process_identity, version_string,
};
pub use migrate::migrate_legacy_data_dir;
pub use tracing_init::init_tracing;
