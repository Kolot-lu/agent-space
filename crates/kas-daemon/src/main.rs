//! The `kas` binary: composition root and command-line interface.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use clap::{Parser, Subcommand};
use kas_daemon::{
    ComposeOptions, Config, compose, default_bind_addr, default_data_dir, init_tracing,
    migrate_legacy_data_dir, run_doctor,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use uuid::Uuid;

#[derive(Debug, Parser)]
#[command(name = "kas", version, about = "Kolot Agent Space daemon")]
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
}

#[tokio::main]
async fn main() -> ExitCode {
    if let Err(err) = init_tracing() {
        // Subscriber may already be set in tests; keep going for the binary.
        eprintln!("tracing: {err}");
    }
    let cli = Cli::parse();
    match cli.command {
        Commands::Serve(args) => match serve(args).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error: {err:#}");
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
    }
}

async fn serve(args: ServeArgs) -> anyhow::Result<()> {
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
    let config = Config::new(data_dir, ui_token, args.bind, args.provider);
    let composed = compose(ComposeOptions {
        config,
        fake_binary: None,
        fake_script: None,
    })
    .await?;
    let (router, listener) = composed.into_router_and_listener();
    let bound = listener.local_addr()?;
    tracing::info!(%bound, "UI WebSocket and MCP listening on {bound}");
    println!("UI WebSocket: ws://{bound}/ui");
    println!("MCP:          http://{bound}/mcp");
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn doctor() -> anyhow::Result<ExitCode> {
    let report = run_doctor(None).await?;
    let (lines, ok) = kas_daemon::format_report(&report);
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
