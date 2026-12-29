//! The `kas` binary: composition root and command-line interface.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use clap::{CommandFactory, FromArgMatches};
use kas_daemon::{
    ArchiveOptions, BackupCliArgs, BackupCommands, Cli, Commands, ComposeOptions, Config,
    ConnectCliArgs, DataDirLock, DevicesAction, DevicesArgs, DevicesCliArgs, DevicesCommands,
    ExportCliArgs, ImportCliArgs, ImportModeArg, PairCliArgs, PanicCliArgs, ProviderClis,
    ProviderCommands, SchemaTooNewError, SecretsBackend, ServeArgs, StopArgs, StopCliArgs,
    UpdateArgs, UpdateCliArgs, UpdateOptions, compose_with_rollback, default_data_dir,
    followed_sidecar, init_tracing, launch_background, migrate_legacy_data_dir, restart_now,
    run_backup_list, run_backup_restore, run_connect, run_devices, run_doctor_cli, run_exec,
    run_export, run_import, run_pair, run_panic_cli, run_provider_install, run_service, run_stop,
    run_update_cli, save_keep_running, serve_token, shutdown_signal, start_background,
    take_keep_running, version_string,
};
use kas_remote::IrohSettings;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use time::UtcOffset;

fn version_static() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(version_string).as_str()
}

fn main() -> ExitCode {
    // `time` can only read the local offset while the process is still single-threaded.
    let (local_offset, local_offset_fallback) = match UtcOffset::current_local_offset() {
        Ok(offset) => (offset, false),
        Err(_) => (UtcOffset::UTC, true),
    };
    let cli = parse_cli();
    let log_file = match &cli.command {
        Commands::Serve(args) => args.log_file.as_deref(),
        _ => None,
    };
    if let Err(err) = init_tracing(log_file) {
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
    runtime.block_on(async_main(cli, local_offset))
}

fn parse_cli() -> Cli {
    // Version includes runtime exe mtime/size; clap needs a `'static` string.
    let matches = Cli::command().version(version_static()).get_matches();
    match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(err) => err.exit(),
    }
}

async fn async_main(cli: Cli, local_offset: UtcOffset) -> ExitCode {
    match cli.command {
        Commands::Serve(args) => match Box::pin(serve(args, local_offset)).await {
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
        Commands::Stop(args) => stop(args).await,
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
        Commands::Connect(args) => {
            run_connect(ConnectCliArgs {
                listen: args.listen,
                data_dir: args.data_dir,
                exit_with_daemon: args.exit_with_daemon,
            })
            .await
        }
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
        Commands::Devices(args) => devices(args).await,
        Commands::Provider(args) => match args.command {
            ProviderCommands::Install { provider, data_dir } => {
                run_provider_install(provider, data_dir).await
            }
        },
        Commands::Service(args) => run_service(args),
        Commands::Export(args) => {
            run_export(ExportCliArgs {
                data_dir: args.data_dir,
                projects: args.projects,
                all: args.all,
                options: ArchiveOptions {
                    include_history: args.sections.history,
                    include_index: args.sections.index,
                    include_attachments: args.sections.attachments,
                },
                output: args.output,
            })
            .await
        }
        Commands::Import(args) => {
            run_import(ImportCliArgs {
                data_dir: args.data_dir,
                file: args.file,
                dry_run: args.dry_run,
                mode: args.mode.map(|mode| match mode {
                    ImportModeArg::Copy => kas_app::ImportMode::Copy,
                    ImportModeArg::Replace => kas_app::ImportMode::Replace,
                    ImportModeArg::Merge => kas_app::ImportMode::Merge,
                }),
                repos: args.repos,
                confirm_mismatch: args.confirm_mismatch,
            })
            .await
        }
        Commands::Update(args) => update(args).await,
    }
}

async fn devices(args: DevicesArgs) -> ExitCode {
    run_devices(DevicesCliArgs {
        bind: args.daemon.bind,
        token: args.daemon.token,
        data_dir: args.daemon.data_dir,
        action: match args.command {
            Some(DevicesCommands::Revoke { device }) => DevicesAction::Revoke(device),
            Some(DevicesCommands::List) | None => DevicesAction::List,
        },
    })
    .await
}

async fn stop(args: StopArgs) -> ExitCode {
    run_stop(StopCliArgs {
        bind: args.daemon.bind,
        token: args.daemon.token,
        data_dir: args.daemon.data_dir,
        force: args.force,
        sidecar: followed_sidecar(args.daemon.bind, args.sidecar),
        wait: Duration::from_secs(30),
    })
    .await
}

async fn update(args: UpdateArgs) -> ExitCode {
    run_update_cli(
        UpdateCliArgs {
            bind: args.daemon.bind,
            token: args.daemon.token,
            data_dir: args.daemon.data_dir,
            check: args.check,
            yes: args.yes,
        },
        UpdateOptions::from_env(),
    )
    .await
}

/// Says which PATH the daemon looks up tools in and hands to agents and commands.
fn log_tool_path(note: Option<&str>) {
    if let Some(note) = note {
        tracing::warn!(
            "could not read the login shell's PATH: {note}; added the usual tool folders instead"
        );
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    tracing::info!(path = %path.to_string_lossy(), "PATH for tools, agents and commands");
}

async fn serve(args: ServeArgs, local_offset: UtcOffset) -> anyhow::Result<()> {
    // Checked first: a wrong value must not migrate data or start a background daemon.
    let secrets_backend = SecretsBackend::from_env()?;
    let data_dir = if let Some(path) = args.data_dir {
        path
    } else {
        let data_dir = default_data_dir()?;
        migrate_legacy_data_dir(&data_dir)?;
        data_dir
    };
    if args.mode.should_detach() {
        return launch_background(&data_dir, args.bind).await;
    }
    let started_by = args.mode.started_by();
    log_tool_path(args.path_note.as_deref());
    let iroh = args
        .iroh
        .then(|| IrohSettings::new(args.iroh_relay.as_deref(), args.iroh_no_default_relays))
        .transpose()?;
    // Lets an offline `kas update` see that a daemon owns this directory.
    let data_dir_lock = DataDirLock::acquire(&data_dir)?;
    if data_dir_lock.is_none() {
        tracing::warn!("another process holds {}", data_dir.display());
    }
    let ui_token = serve_token(args.token, &data_dir)?;
    let config = Config::new(data_dir, ui_token, args.bind, args.provider)
        .with_allow_remote(args.allow_remote)
        .with_iroh(iroh)
        .with_update(UpdateOptions::from_env())
        .with_started_by(started_by)
        .with_secrets_backend(secrets_backend);
    let update_options = config.update.clone();
    let state_dir = config.data_dir.clone();
    // Boxed: the future is too large for the stack on Windows (clippy::large_futures).
    let (composed, startup) = Box::pin(compose_with_rollback(ComposeOptions {
        config,
        fake_binary: None,
        fake_script: None,
        secrets: None,
        local_offset,
        fake_skills_dir: false,
        preview_ports: None,
        provider_clis: ProviderClis::Installed,
    }))
    .await?;
    let update = composed.update.clone();
    start_background(&update, &startup).await;
    if take_keep_running(&state_dir) {
        composed.shutdown.set_keep_running(true);
    }
    if started_by == kas_server::StartedBy::App {
        let timing = kas_server::IdleExit::after(Duration::from_secs(args.mode.idle_exit_secs));
        tokio::spawn(composed.idle_exit_task(timing));
    }
    let shutdown = composed.shutdown.clone();
    let shutdown_state = shutdown.clone();
    let agents = Arc::clone(&composed.agents);
    let commands = Arc::clone(&composed.commands);
    let forge = Arc::clone(&composed.forge);
    let iroh = composed.iroh.clone();
    let processes = composed.processes.clone();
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
    if let Some(iroh) = iroh {
        iroh.shutdown().await;
    }
    forge.shutdown();
    // Also after Ctrl+C or a signal: before their processes are killed below.
    agents.suspend_all().await;
    commands.shutdown().await;
    // Agent CLIs and their children; `restart_now` execs without running destructors.
    processes.kill_all().await;
    if update.restart.is_requested() {
        save_keep_running(&state_dir, shutdown_state.keep_running());
        drop(data_dir_lock);
        return Err(restart_now(&update_options));
    }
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
