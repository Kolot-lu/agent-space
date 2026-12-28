//! `kas provider install claude`: downloads the adapter KAS starts Claude Code with.
//! Needs no running daemon and no database, so it works before `kas service install`.

use super::shutdown::signal;
use crate::compose::PROVIDERS_DIR;
use crate::config::default_data_dir;
use kas_app::{
    ADAPTER_ONLY_DIR, ArtifactFetcher, CancelFlag, InstallPlan, InstallPlanner, InstallProgress,
    InstallStep, download_adapter,
};
use kas_domain::ProviderId;
use kas_providers::{
    ProviderInstallPlanner, SearchRoots, find_provider_cli, managed_adapter,
    resolve_claude_acp_binary,
};
use kas_runtime::HttpArtifactFetcher;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

const EXIT_REFUSED: u8 = 1;
const EXIT_FAILED: u8 = 2;

/// What [`run_provider_install_io`] works with.
pub struct ProviderInstallEnv {
    /// Provider named on the command line.
    pub provider: String,
    /// Data directory of the daemon.
    pub data_dir: PathBuf,
    /// The provider CLI found on this computer.
    pub cli: Option<PathBuf>,
    /// The user's own adapter, which KAS prefers to its copy.
    pub users_adapter: Option<PathBuf>,
    /// Reads the latest adapter release.
    pub planner: Arc<dyn InstallPlanner>,
    /// Downloads it.
    pub fetcher: Arc<dyn ArtifactFetcher>,
    /// Stops the download.
    pub cancel: CancelFlag,
}

/// Runs `kas provider install` for this computer on the real streams.
pub async fn run_provider_install(provider: String, data_dir: Option<PathBuf>) -> ExitCode {
    let mut out = io::stdout();
    let mut err = io::stderr();
    let env = match host_env(provider, data_dir) {
        Ok(env) => env,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return ExitCode::from(EXIT_FAILED);
        }
    };
    let cancel = env.cancel.clone();
    // Ctrl-C ends the download through the cancel flag, so its partial files are removed.
    let interrupt = tokio::spawn(async move {
        signal().await;
        cancel.cancel();
    });
    let code = run_provider_install_io(env, &mut out, &mut err).await;
    interrupt.abort();
    ExitCode::from(code)
}

fn host_env(provider: String, data_dir: Option<PathBuf>) -> Result<ProviderInstallEnv, String> {
    let data_dir = match data_dir {
        Some(dir) => dir,
        None => default_data_dir().map_err(|err| err.to_string())?,
    };
    let fetcher: Arc<dyn ArtifactFetcher> =
        Arc::new(HttpArtifactFetcher::new().map_err(|err| err.to_string())?);
    let claude = ProviderId::new("claude").map_err(|err| err.to_string())?;
    Ok(ProviderInstallEnv {
        provider,
        data_dir,
        cli: find_provider_cli(&claude, &SearchRoots::host()),
        users_adapter: resolve_claude_acp_binary(),
        planner: Arc::new(ProviderInstallPlanner::new(Arc::clone(&fetcher))),
        fetcher,
        cancel: CancelFlag::new(),
    })
}

/// Testable entry: exit 0 done or nothing to do, 1 refused, 2 failed.
pub async fn run_provider_install_io(
    env: ProviderInstallEnv,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    match run(env, out, err).await {
        Ok(code) => code,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            EXIT_FAILED
        }
    }
}

async fn run(
    env: ProviderInstallEnv,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    if env.provider != "claude" {
        let _ = writeln!(
            err,
            "error: only `claude` can be installed from the command line; install `{}` with its \
             own installer",
            env.provider
        );
        return Ok(EXIT_REFUSED);
    }
    if let Some(adapter) = &env.users_adapter {
        let _ = writeln!(
            out,
            "KAS uses your adapter at {}. Nothing to download.",
            adapter.display()
        );
        return Ok(0);
    }
    let providers_root = env.data_dir.join(PROVIDERS_DIR);
    let installed = managed_adapter(&providers_root);
    if let Some(adapter) = &installed
        && !adapter.starts_with(providers_root.join(ADAPTER_ONLY_DIR))
    {
        let _ = writeln!(
            out,
            "The adapter came with the Claude Code the app installed. Nothing to download."
        );
        return Ok(0);
    }
    if env.cli.is_none() {
        let _ = writeln!(
            err,
            "error: Claude Code is not installed on this computer. Install it, sign in with \
             `claude`, then run this command again"
        );
        return Ok(EXIT_REFUSED);
    }
    let claude = ProviderId::new("claude").map_err(|err| err.to_string())?;
    let plan = env
        .planner
        .adapter(&claude)
        .await
        .map_err(|err| format!("could not read the latest adapter release: {err}"))?;
    let latest = providers_root
        .join(ADAPTER_ONLY_DIR)
        .join(&plan.version)
        .join(&plan.entry);
    if !latest.is_file() {
        let _ = writeln!(out, "{}", download_line(&plan));
        let _ = out.flush();
    }
    let step = AtomicU64::new(0);
    let (adapter, downloaded) = download_adapter(
        &plan,
        env.fetcher.as_ref(),
        &providers_root,
        &|progress| print_progress(&step, &progress),
        &env.cancel,
    )
    .await
    .map_err(|err| format!("download failed: {err}"))?;
    let _ = if downloaded {
        writeln!(out, "Installed {}", adapter.display())
    } else {
        writeln!(
            out,
            "The latest adapter ({}) is already installed at {}",
            plan.version,
            adapter.display()
        )
    };
    Ok(0)
}

fn download_line(plan: &InstallPlan) -> String {
    let size: Option<u64> = plan.artifacts.iter().map(|artifact| artifact.size).sum();
    let size = size.map_or_else(String::new, |bytes| {
        format!(" ({} MB)", bytes.div_ceil(1_000_000))
    });
    format!("Downloading the Claude adapter {}{size}…", plan.version)
}

/// One line for every tenth of the download.
fn print_progress(last: &AtomicU64, progress: &InstallProgress) {
    let Some(total) = progress.total_bytes.filter(|total| *total > 0) else {
        return;
    };
    if progress.step != InstallStep::Download {
        return;
    }
    let tenth = progress.done_bytes.saturating_mul(10) / total;
    if tenth > last.swap(tenth, Ordering::Relaxed) {
        let _ = writeln!(io::stderr(), "  {}%", tenth * 10);
    }
}
