//! `kas update` against a running daemon: it checks, downloads and restarts itself.

use super::{EXIT_ERROR, EXIT_UPDATED, Io};
use crate::cli::ui_client::request_once;
use kas_protocol::{Command, CommandOutput, UpdatePhase, UpdateStatus};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_secs(1);
/// Downloading, draining busy agents and restarting may take a while.
const GIVE_UP: Duration = Duration::from_secs(600);

async fn ask(bind: SocketAddr, token: &str, command: Command) -> Result<UpdateStatus, String> {
    match request_once(bind, token, command).await {
        Ok(CommandOutput::UpdateStatus { status }) => Ok(status),
        Ok(other) => Err(format!("unexpected reply: {other:?}")),
        Err(error) => Err(error.to_string()),
    }
}

pub(super) async fn run(bind: SocketAddr, token: &str, check: bool, io: &mut Io<'_>) -> u8 {
    let status = match ask(bind, token, Command::CheckForUpdate).await {
        Ok(status) => settle(bind, token, status, io).await,
        Err(message) => Err(message),
    };
    let status = match status {
        Ok(status) => status,
        Err(message) => return io.fail(&message),
    };
    if let Some(reason) = &status.error {
        return io.fail(reason);
    }
    let Some(next) = status.available.clone() else {
        // A daemon that checks nothing would otherwise only claim to be up to date.
        if let Some(reason) = &status.cannot_install_reason {
            io.say(reason);
        }
        return io.up_to_date(&status.current);
    };
    io.announce(&status.current, &next);
    if check {
        return EXIT_UPDATED;
    }
    if !status.can_install {
        let reason = status
            .cannot_install_reason
            .as_deref()
            .unwrap_or("this build cannot update itself");
        return io.fail(reason);
    }
    if !io.confirmed(&next) {
        io.say("Aborted.");
        return EXIT_ERROR;
    }
    let apply = Command::ApplyUpdate {
        version: next.clone(),
        force: false,
    };
    if let Err(message) = ask(bind, token, apply).await {
        return io.fail(&message);
    }
    io.say("installing; the daemon restarts when it is done...");
    wait_for(bind, token, &next, io).await
}

/// A check or download that was already running (the one at daemon start) decides what is on
/// offer; wait for it instead of reporting "up to date" or applying a half-downloaded update.
async fn settle(
    bind: SocketAddr,
    token: &str,
    mut status: UpdateStatus,
    io: &mut Io<'_>,
) -> Result<UpdateStatus, String> {
    let started = Instant::now();
    let mut seen = None;
    while matches!(
        status.phase,
        UpdatePhase::Checking | UpdatePhase::Downloading
    ) {
        if started.elapsed() > GIVE_UP {
            return Err("timed out waiting for the daemon to finish its update check".to_owned());
        }
        if seen != Some(status.phase) {
            seen = Some(status.phase);
            io.say(match status.phase {
                UpdatePhase::Checking => "the daemon is checking for updates...",
                _ => "the daemon is downloading the update...",
            });
        }
        tokio::time::sleep(POLL).await;
        status = ask(bind, token, Command::GetUpdateStatus).await?;
    }
    Ok(status)
}

/// Polls until the daemon runs `next`. The connection drops during the restart; that is expected.
async fn wait_for(bind: SocketAddr, token: &str, next: &str, io: &mut Io<'_>) -> u8 {
    let started = Instant::now();
    let mut seen = None;
    while started.elapsed() < GIVE_UP {
        tokio::time::sleep(POLL).await;
        let Ok(status) = ask(bind, token, Command::GetUpdateStatus).await else {
            continue;
        };
        if status.current == next {
            io.say(&format!("updated to {next}"));
            return EXIT_UPDATED;
        }
        let working = matches!(
            status.phase,
            UpdatePhase::Downloading
                | UpdatePhase::Ready
                | UpdatePhase::Draining
                | UpdatePhase::Applying
        );
        if let (false, Some(reason)) = (working, &status.error) {
            return io.fail(reason);
        }
        if seen != Some(status.phase) {
            seen = Some(status.phase);
            io.say(&format!("{:?}", status.phase).to_ascii_lowercase());
        }
    }
    io.fail("timed out waiting for the daemon to finish the update")
}
