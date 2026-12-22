//! The `kas` binary: composition root and command-line interface.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use kas_daemon::{
    BackupCliArgs, ComposeOptions, Config, ExecArgs, PairCliArgs, PanicCliArgs, SchemaTooNewError,
    compose, default_bind_addr, default_data_dir, init_tracing, migrate_legacy_data_dir,
    run_backup_list, run_backup_restore, run_doctor_cli, run_exec, run_pair, run_panic_cli,
    version_string,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use time::UtcOffset;
use uuid::Uuid;

fn version_static() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(version_string).as_str()
}

#[derive(Debug, Parser)]
#[command(name = "kas", about = "Kolot Agent Space daemon")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Open SQLite, wire adapters and serve the UI WebSocket.
    Serve(ServeArgs),
    /// Print provider and git health checks.
    Doctor,
    /// Stop all agent commands and pause every pausable agent (UI Panic).
    Panic(PanicArgs),
    /// List or restore database backups (works offline).
    Backup(BackupArgs),
    /// Resolve agent secrets and run a program with masked output.
    Exec(ExecArgs),
    /// Create a one-time code to pair another device with this daemon.
    Pair(PairArgs),
}

#[derive(Debug, clap::Args)]
struct ServeArgs {
    /// Bind address for the UI WebSocket (`GET /ui`).
    #[arg(long, default_value_t = default_bind_addr())]
    bind: SocketAddr,
    /// UI bearer token (or env `KAS_UI_TOKEN`). Generated when unset.
    #[arg(long, env = "KAS_UI_TOKEN")]
    token: Option<String>,
    /// Data directory for the database and worktrees.
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// Default provider id for global model defaults (`claude` when unset).
    #[arg(long, default_value = "claude")]
    provider: String,
    /// Allow a non-loopback `--bind`. Paired devices authenticate with signed keys; the UI token
    /// and `/mcp` stay loopback-only.
    #[arg(long)]
    allow_remote: bool,
}

/// How a client subcommand finds the running daemon.
#[derive(Debug, clap::Args)]
struct DaemonTarget {
    /// Address of the running daemon UI WebSocket (`GET /ui`).
    #[arg(long, default_value_t = default_bind_addr())]
    bind: SocketAddr,
    /// UI bearer token (or env `KAS_UI_TOKEN`, or `{data-dir}/ui.token`).
    #[arg(long, env = "KAS_UI_TOKEN")]
    token: Option<String>,
    /// Data directory that may contain `ui.token`.
    #[arg(long)]
    data_dir: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
struct PanicArgs {
    #[command(flatten)]
    daemon: DaemonTarget,
    /// Skip the confirmation prompt.
    #[arg(long)]
    yes: bool,
}

#[derive(Debug, clap::Args)]
struct PairArgs {
    #[command(flatten)]
    daemon: DaemonTarget,
    /// The paired device may only read.
    #[arg(long)]
    view_only: bool,
    /// Label for the new device.
    #[arg(long)]
    name: Option<String>,
}

#[derive(Debug, clap::Args)]
struct BackupArgs {
    #[command(subcommand)]
    command: BackupCommands,
    /// Data directory containing `backups/`.
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum BackupCommands {
    /// List backup files.
    List,
    /// Stage a backup to restore on next start.
    Restore {
        /// Exact backup file name.
        name: String,
    },
}

fn main() -> ExitCode {
    // `time` can only read the local offset while the process is still single-threaded.
    let (local_offset, local_offset_fallback) = match UtcOffset::current_local_offset() {
        Ok(offset) => (offset, false),
        Err(_) => (UtcOffset::UTC, true),
    };
    if let Err(err) = init_tracing() {
        // Subscriber may already be set in tests; keep going for the binary.
        eprintln!("tracing: {err}");
    }
    if local_offset_fallback {
        tracing::warn!(
            "could not read local UTC offset before starting the runtime; using UTC for provider limit times"
        );
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("error: failed to build tokio runtime: {err:#}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(async_main(local_offset))
}

async fn async_main(local_offset: UtcOffset) -> ExitCode {
    // Version includes runtime exe mtime/size; clap needs a `'static` string.
    let matches = Cli::command().version(version_static()).get_matches();
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(err) => err.exit(),
    };
    match cli.command {
        Commands::Serve(args) => match serve(args, local_offset).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                if let Some(schema) = err.downcast_ref::<SchemaTooNewError>() {
                    eprintln!("{schema}");
                } else {
                    eprintln!("error: {err:#}");
                }
                ExitCode::FAILURE
            }
        },
        Commands::Doctor => match doctor().await {
            Ok(code) => code,
            Err(err) => {
                eprintln!("error: {err:#}");
                ExitCode::FAILURE
            }
        },
        Commands::Panic(args) => {
            run_panic_cli(PanicCliArgs {
                bind: args.daemon.bind,
                token: args.daemon.token,
                data_dir: args.daemon.data_dir,
                yes: args.yes,
            })
            .await
        }
        Commands::Backup(args) => {
            let cli_args = BackupCliArgs {
                data_dir: args.data_dir,
            };
            match args.command {
                BackupCommands::List => run_backup_list(cli_args),
                BackupCommands::Restore { name } => run_backup_restore(cli_args, &name),
            }
        }
        Commands::Exec(args) => run_exec(args).await,
        Commands::Pair(args) => {
            run_pair(PairCliArgs {
                bind: args.daemon.bind,
                token: args.daemon.token,
                data_dir: args.daemon.data_dir,
                view_only: args.view_only,
                name: args.name,
            })
            .await
        }
    }
}

async fn serve(args: ServeArgs, local_offset: UtcOffset) -> anyhow::Result<()> {
    let data_dir = if let Some(path) = args.data_dir {
        path
    } else {
        let data_dir = default_data_dir()?;
        migrate_legacy_data_dir(&data_dir)?;
        data_dir
    };
    let (ui_token, ephemeral) = match args.token {
        Some(token) => (token, false),
        None => (Uuid::now_v7().to_string(), true),
    };
    if ephemeral {
        println!("UI token (ephemeral): {ui_token}");
    }
    let config = Config::new(data_dir, ui_token, args.bind, args.provider)
        .with_allow_remote(args.allow_remote);
    let composed = compose(ComposeOptions {
        config,
        fake_binary: None,
        fake_script: None,
        secrets: None,
        local_offset,
        fake_skills_dir: false,
    })
    .await?;
    let shutdown = composed.shutdown.clone();
    let commands = Arc::clone(&composed.commands);
    let (router, listener) = composed.into_router_and_listener();
    let bound = listener.local_addr()?;
    tracing::info!(%bound, "UI WebSocket and MCP listening on {bound}");
    println!("UI WebSocket: ws://{bound}/ui");
    println!("MCP:          http://{bound}/mcp");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        tokio::select! {
            () = shutdown_signal() => {},
            () = shutdown.wait() => {
                tracing::info!("shutdown requested via UI command");
            },
        }
    })
    .await?;
    commands.shutdown().await;
    Ok(())
}

async fn doctor() -> anyhow::Result<ExitCode> {
    let (lines, ok) = run_doctor_cli(None).await?;
    for line in &lines {
        println!("{line}");
    }
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::warn!(error = %err, "failed to install Ctrl+C handler");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to install SIGTERM handler");
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
