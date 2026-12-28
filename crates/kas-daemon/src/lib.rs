//! Composition root library used by the `kas` binary and integration tests.
//!
//! Wires concrete adapters into [`kas_app::Deps`], builds [`kas_server::UiServer`], and exposes
//! `doctor` checks. Application crates stay free of binary-only glue.

#![allow(clippy::print_stdout, clippy::print_stderr)]

mod archive_deps;
mod cli;
mod compose;
mod config;
mod doctor;
mod doctor_browser;
mod doctor_env;
mod doctor_secrets;
mod doctor_storage;
#[cfg(test)]
mod doctor_tests;
mod embed_jobs;
mod fake_binary;
mod identity;
mod iroh_info;
mod memory_jobs;
mod memory_settings;
mod migrate;
mod model_catalog_jobs;
mod overlap_jobs;
mod plan_index_jobs;
mod secrets_backend;
mod semantic_search;
mod storage_jobs;
mod summary_jobs;
mod system;
mod tracing_init;
mod update;

pub use cli::{
    BackupArgs, BackupCliArgs, BackupCommands, Cli, Commands, ConnectArgs, ConnectCliArgs,
    DaemonTarget, DevicesAction, DevicesArgs, DevicesCliArgs, DevicesCommands, ExecArgs,
    ExportArgs, ExportCliArgs, ExportSections, ImportArgs, ImportCliArgs, ImportModeArg, PairArgs,
    PairCliArgs, PanicArgs, PanicCliArgs, ProviderArgs, ProviderCommands, ProviderInstallEnv,
    ServeArgs, ServeMode, ServiceArgs, ServiceCommands, ServiceContext, ServiceDataArgs,
    ServiceInstallArgs, ServiceLogsArgs, StartedByArg, StopArgs, StopCliArgs, UpdateArgs,
    UpdateCliArgs, background_log, followed_sidecar, launch_background, run_backup_list,
    run_backup_restore, run_connect, run_devices, run_devices_io, run_exec, run_exec_io,
    run_export, run_export_io, run_import, run_import_dry_run, run_import_io, run_inspect_io,
    run_pair, run_pair_io, run_panic_cli, run_panic_cli_io, run_provider_install,
    run_provider_install_io, run_service, run_service_io, run_stop, run_stop_io, run_update_cli,
    run_update_cli_io, serve_token, shutdown_signal,
};
pub use compose::{ComposeOptions, Composed, ProviderClis, SchemaTooNewError, compose};
pub use config::{Config, default_bind_addr, default_data_dir};
pub use doctor::{format_report, run_doctor, run_doctor_cli};
pub use fake_binary::resolve_fake_binary;
pub use identity::{
    ExeMeta, current_exe_meta, exe_meta_from_path, format_build_identity, git_label,
    process_identity, version_string,
};
pub use kas_app::ArchiveOptions;
pub use migrate::migrate_legacy_data_dir;
pub use secrets_backend::SecretsBackend;
pub use tracing_init::init_tracing;
pub use update::{
    DEFAULT_FEED, DataDirLock, ExeInstaller, FEED_ENV, HEALTH_DELAY, HttpReleaseFeed,
    JsonStateFile, LOCK_FILE, RestartRequest, STATE_FILE, StoreUnavailable, UPDATE_KEYS,
    UpdateOptions, UpdateRuntime, after_recovery, begin as begin_update, compose_with_rollback,
    restart_now, rollback_and_restart, save_keep_running, spawn_scheduler, start_background,
    store_failed, take_keep_running, watch_health,
};
