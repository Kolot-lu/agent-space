//! `kas service`: install, remove and inspect the daemon as an OS service.

use super::service_args::{
    ServiceArgs, ServiceCommands, ServiceDataArgs, ServiceInstallArgs, ServiceLogsArgs,
};
use crate::config::default_data_dir;
use kas_runtime::service::{
    CommandExec, LogSource, ServiceEnv, ServiceKind, ServiceManager, ServiceSpec, Step, SystemExec,
    tail_lines,
};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const EXIT_FAILED: u8 = 2;
const EXIT_NOT_RUNNING: u8 = 3;

const TOKEN_REFUSED: &str = "--token is not stored in a service. Set KAS_UI_TOKEN in the \
service environment instead (Linux: put KAS_UI_TOKEN=<token> in service.env inside the data \
directory), or leave it unset so the daemon creates one.";

const ROOT_REFUSED: &str = "this system service would run as root and give every agent full \
control of the machine: run `kas service install` as a normal user instead (without --system or \
sudo), or add --allow-root to install it anyway.";

/// Everything `kas service` needs from the machine; tests pass their own.
pub struct ServiceContext<'a> {
    /// Format of the unit to write.
    pub kind: ServiceKind,
    /// Runs `launchctl`, `systemctl`, `schtasks`.
    pub exec: &'a dyn CommandExec,
    /// Current user and unit folders.
    pub env: ServiceEnv,
    /// Absolute path of the `kas` binary the unit starts.
    pub exe: PathBuf,
    /// Data directory used when `--data-dir` is not given.
    pub default_data_dir: PathBuf,
    /// `PATH` of this shell, copied into the service (not used by Task Scheduler).
    pub path: Option<String>,
    /// Value of `KAS_UI_TOKEN` in this shell (a `--token` equal to it came from the env var).
    pub env_token: Option<String>,
}

/// Runs `kas service` against the real OS.
pub fn run_service(args: ServiceArgs) -> ExitCode {
    let context = ServiceKind::host(args.system)
        .map_err(|err| err.to_string())
        .and_then(|kind| super::service_env::os_context(kind, &SystemExec));
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    match context {
        Ok(context) => ExitCode::from(run_service_io(args, &context, &mut out, &mut err)),
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            ExitCode::from(EXIT_FAILED)
        }
    }
}

/// Testable entry: same behaviour as [`run_service`] with an injected context and output.
pub fn run_service_io(
    args: ServiceArgs,
    ctx: &ServiceContext<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let result = match args.command {
        ServiceCommands::Install(install) => install_cmd(&install, ctx, out),
        ServiceCommands::Uninstall(data) => uninstall_cmd(&data, ctx, out),
        ServiceCommands::Status(data) => status_cmd(&data, ctx, out),
        ServiceCommands::Logs(logs) => logs_cmd(&logs, ctx, out),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            EXIT_FAILED
        }
    }
}

fn data_dir(arg: Option<&PathBuf>, ctx: &ServiceContext<'_>) -> PathBuf {
    arg.cloned().unwrap_or_else(|| ctx.default_data_dir.clone())
}

fn serve_words(
    install: &ServiceInstallArgs,
    data_dir: &Path,
    log_file: Option<&Path>,
) -> Vec<String> {
    let serve = &install.serve;
    let mut words: Vec<String> = vec![
        "serve".into(),
        "--bind".into(),
        serve.bind.to_string(),
        "--data-dir".into(),
        data_dir.to_string_lossy().into_owned(),
        "--provider".into(),
        serve.provider.clone(),
    ];
    if serve.allow_remote {
        words.push("--allow-remote".into());
    }
    if serve.iroh {
        words.push("--iroh".into());
    }
    if let Some(relay) = &serve.iroh_relay {
        words.extend(["--iroh-relay".into(), relay.clone()]);
    }
    if serve.iroh_no_default_relays {
        words.push("--iroh-no-default-relays".into());
    }
    if let Some(file) = log_file {
        words.extend(["--log-file".into(), file.to_string_lossy().into_owned()]);
    }
    words
}

fn install_cmd(
    install: &ServiceInstallArgs,
    ctx: &ServiceContext<'_>,
    out: &mut dyn Write,
) -> Result<u8, String> {
    if install.serve.token.is_some() && install.serve.token != ctx.env_token {
        return Err(TOKEN_REFUSED.to_owned());
    }
    let as_root = ctx.kind == ServiceKind::SystemdSystem && ctx.env.user == "root";
    if as_root && !install.allow_root {
        return Err(ROOT_REFUSED.to_owned());
    }
    let data_dir = data_dir(install.serve.data_dir.as_ref(), ctx);
    let log_dir = data_dir.join("logs");
    let windows = ctx.kind == ServiceKind::TaskScheduler;
    // Task Scheduler keeps no output, so the daemon writes its own log file there.
    let log_file = install
        .serve
        .log_file
        .clone()
        .or_else(|| windows.then(|| log_dir.join("kas.log")));
    // Only `PATH` is copied; the logon task already runs with the user's environment.
    let env: Vec<(String, String)> = ctx
        .path
        .iter()
        .filter(|_| !windows)
        .map(|path| ("PATH".to_owned(), path.clone()))
        .collect();
    let spec = ServiceSpec {
        exe: ctx.exe.clone(),
        args: serve_words(install, &data_dir, log_file.as_deref()),
        log_dir,
        data_dir,
        env,
    };
    let manager = ServiceManager::new(ctx.kind, &ctx.env, ctx.exec);
    let steps = manager.install_steps(&spec).map_err(|e| e.to_string())?;
    if install.dry_run {
        print_dry_run(ctx, &spec, &steps, out);
        return Ok(0);
    }
    std::fs::create_dir_all(&spec.log_dir)
        .map_err(|e| format!("create {}: {e}", spec.log_dir.display()))?;
    manager.apply(&steps).map_err(|e| e.to_string())?;
    let _ = writeln!(out, "Service installed and started.");
    if !spec.env.is_empty() {
        let _ = writeln!(
            out,
            "Service PATH copied from this shell; re-run install if your provider CLIs move."
        );
    }
    print_state(&manager, &spec.data_dir, out)?;
    if let Some(hint) = manager.linger_hint().map_err(|e| e.to_string())? {
        let _ = writeln!(out, "{hint}");
    }
    let _ = writeln!(out, "Run `kas pair` to connect your computer.");
    Ok(0)
}

fn print_dry_run(
    ctx: &ServiceContext<'_>,
    spec: &ServiceSpec,
    steps: &[Step],
    out: &mut dyn Write,
) {
    for step in steps {
        match step {
            Step::Write(path, _) => {
                let _ = writeln!(out, "# write {}", path.display());
                let _ = write!(out, "{}", ctx.kind.render(spec, &ctx.env.user));
            }
            Step::Remove(path) => {
                let _ = writeln!(out, "# remove {}", path.display());
            }
            Step::Run(cmd) | Step::TryRun(cmd) => {
                let _ = writeln!(out, "$ {}", cmd.display());
            }
        }
    }
}

fn print_state(
    manager: &ServiceManager<'_>,
    data_dir: &Path,
    out: &mut dyn Write,
) -> Result<bool, String> {
    let state = manager.status(data_dir).map_err(|e| e.to_string())?;
    let line = match (state.installed, state.running) {
        (false, _) => "Service: not installed".to_owned(),
        (true, true) => "Service: installed, running".to_owned(),
        (true, false) => format!("Service: installed, not running ({})", state.detail),
    };
    let _ = writeln!(out, "{line}");
    Ok(state.running)
}

fn uninstall_cmd(
    data: &ServiceDataArgs,
    ctx: &ServiceContext<'_>,
    out: &mut dyn Write,
) -> Result<u8, String> {
    let data_dir = data_dir(data.data_dir.as_ref(), ctx);
    let manager = ServiceManager::new(ctx.kind, &ctx.env, ctx.exec);
    let steps = manager
        .uninstall_steps(&data_dir)
        .map_err(|e| e.to_string())?;
    manager.apply(&steps).map_err(|e| e.to_string())?;
    let _ = writeln!(
        out,
        "Service removed. Data in {} was left alone.",
        data_dir.display()
    );
    Ok(0)
}

fn status_cmd(
    data: &ServiceDataArgs,
    ctx: &ServiceContext<'_>,
    out: &mut dyn Write,
) -> Result<u8, String> {
    let manager = ServiceManager::new(ctx.kind, &ctx.env, ctx.exec);
    let running = print_state(&manager, &data_dir(data.data_dir.as_ref(), ctx), out)?;
    Ok(if running { 0 } else { EXIT_NOT_RUNNING })
}

fn logs_cmd(
    logs: &ServiceLogsArgs,
    ctx: &ServiceContext<'_>,
    out: &mut dyn Write,
) -> Result<u8, String> {
    let log_dir = data_dir(logs.target.data_dir.as_ref(), ctx).join("logs");
    let manager = ServiceManager::new(ctx.kind, &ctx.env, ctx.exec);
    match manager.log_source(&log_dir, logs.lines) {
        LogSource::Files(files) => {
            for file in files {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let _ = writeln!(out, "==> {} <==", file.display());
                let _ = writeln!(out, "{}", tail_lines(&text, logs.lines));
            }
        }
        LogSource::Run(cmd) => {
            let output = ctx.exec.run(&cmd).map_err(|e| e.to_string())?;
            if !output.success {
                return Err(format!(
                    "`{}` failed: {}",
                    cmd.display(),
                    output.stderr.trim()
                ));
            }
            let _ = write!(out, "{}", output.stdout);
        }
    }
    Ok(0)
}

/// Default data directory for the service subcommands.
pub(super) fn resolve_default_data_dir() -> Result<PathBuf, String> {
    default_data_dir().map_err(|e| e.to_string())
}
