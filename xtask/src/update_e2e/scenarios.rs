//! The update scenarios that install a new version: unsupervised, supervised, rolled back, offline.

use super::build::{INSTALLED, NEXT};
use super::feed::Signing;
use super::proc::{Done, Host, Running, wait_until};
use super::{Context, Result, ensure, fail, say};
use std::net::TcpListener;
use std::time::{Duration, Instant};

const UPDATE_TIMEOUT: Duration = Duration::from_secs(300);
/// The new binary must stay up this long (30 s in the daemon) before it is confirmed.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(120);

fn host_with_next(context: &Context, installed: &std::path::Path) -> Result<Host> {
    context
        .feed
        .publish(&[context.next_release()], &Signing::Key(&context.key));
    Host::new(installed, &context.feed.base())
}

/// The checks every successful update ends with, once the health delay has passed.
fn assert_confirmed(host: &Host, context: &Context, backup: bool) -> Result {
    wait_until("the update to be confirmed", CONFIRM_TIMEOUT, || {
        (host.phase() == "confirmed").then_some(())
    })?;
    let version = host.version()?;
    ensure(version.contains(NEXT), || {
        format!("installed exe reports `{version}`, expected {NEXT}")
    })?;
    ensure(
        host.sha()? == super::feed::sha256_hex(&read(&context.builds.next.binary)?),
        || "installed exe is not the new build".to_owned(),
    )?;
    ensure(!host.data.join("updates").exists(), || {
        "<data>/updates was not cleaned up".to_owned()
    })?;
    ensure(!host.beside(".kas.new").exists(), || {
        ".kas.new was not cleaned up".to_owned()
    })?;
    ensure(host.beside("kas.prev").exists(), || {
        "kas.prev is missing".to_owned()
    })?;
    let backups = host.backups("before-update");
    ensure(backup != backups.is_empty(), || {
        format!("before-update backups: {backups:?}, expected one: {backup}")
    })
}

fn read(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(super::io_error)
}

/// The output of `kas update --check` against the running daemon when it exits with `code`.
fn check_exits(host: &Host, code: i32) -> Option<Done> {
    let running = host.update(&["--check"], true).ok()?;
    let done = running.wait(Duration::from_secs(60)).ok()?;
    (done.code == Some(code)).then_some(done)
}

/// A finished `kas update --yes` that reports the new version.
fn assert_updated(done: &Done) -> Result {
    ensure(
        done.code == Some(0) && done.text.contains(&format!("updated to {NEXT}")),
        || format!("kas update --yes: {:?}\n{}", done.code, done.text),
    )
}

/// An installed daemon of the old version with the new release on the feed, listening.
fn running_host(context: &Context, supervised: bool) -> Result<(Host, Running)> {
    let host = host_with_next(context, &context.builds.installed.binary)?;
    let mut daemon = host.serve(supervised)?;
    host.wait_listening(Some(&mut daemon))?;
    Ok((host, daemon))
}

/// A daemon that restarts itself (exec on unix, a detached process on Windows).
pub(super) fn unsupervised(context: &Context) -> Result {
    let (host, mut daemon) = running_host(context, false)?;
    say("applying through the running daemon");
    let done = host
        .update(&["--yes"], true)?
        .wait(UPDATE_TIMEOUT)
        .map_err(|err| fail(format!("{err}\ndaemon output:\n{}", daemon.log_tail())))?;
    assert_updated(&done)?;
    host.wait_listening(None)?;
    if cfg!(windows) {
        let code = wait_until("the old process to exit", Duration::from_secs(30), || {
            daemon.finished().map(|done| done.code)
        })?;
        ensure(code == Some(0), || {
            format!("old process exited with {code:?}")
        })?;
    } else {
        ensure(daemon.finished().is_none(), || {
            "the daemon process ended instead of exec-ing the new binary".to_owned()
        })?;
    }
    assert_confirmed(&host, context, true)
}

/// Runs the supervisor loop: restarts `daemon` whenever it exits. `tick` sees each exit code
/// (`None` between exits, before the restart) and returns `true` to stop.
fn supervise(
    host: &Host,
    daemon: &mut Running,
    mut tick: impl FnMut(Option<i32>) -> Result<bool>,
) -> Result {
    let started = Instant::now();
    loop {
        let exit = daemon.finished();
        if tick(exit.as_ref().map(|done| done.code.unwrap_or(-1)))? {
            return Ok(());
        }
        if exit.is_some() {
            *daemon = host.serve(true)?;
        }
        if started.elapsed() > UPDATE_TIMEOUT {
            return Err(fail(format!(
                "the supervised run did not finish in time; daemon output:\n{}",
                daemon.log_tail()
            )));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A supervised daemon stops with exit code 75 and its supervisor starts the new binary.
pub(super) fn supervised(context: &Context) -> Result {
    let (host, mut daemon) = running_host(context, true)?;
    let mut cli = host.update(&["--yes"], true)?;
    let mut codes = Vec::new();
    let mut done = None;
    supervise(&host, &mut daemon, |exit| {
        codes.extend(exit);
        done = cli.finished();
        Ok(done.is_some())
    })?;
    let done = done.ok_or_else(|| fail("kas update did not finish"))?;
    ensure(done.code == Some(0), || {
        format!("kas update --yes: {:?}\n{}", done.code, done.text)
    })?;
    ensure(codes == [75], || {
        format!("daemon exit codes {codes:?}, expected [75]")
    })?;
    assert_confirmed(&host, context, true)
}

/// The new build cannot serve (its port is taken, which is a real crash after the start was
/// counted), so after three starts it puts the old binary and the backup back, exactly once.
pub(super) fn rollback(context: &Context) -> Result {
    let (host, mut daemon) = running_host(context, true)?;
    let _cli = host.update(&["--yes"], true)?;
    let (mut codes, mut port_holder, mut rolled_back) = (Vec::new(), None, false);
    supervise(&host, &mut daemon, |exit| {
        if let Some(code) = exit {
            codes.push(code);
            say(&format!("daemon exit {code}, phase `{}`", host.phase()));
            if codes.len() == 1 {
                // The first exit is the old daemon applying the update; from now on the port is taken.
                port_holder = Some(hold_port(&host)?);
            } else if host.phase() == "rolled_back" {
                port_holder = None;
                rolled_back = true;
            }
        }
        Ok(rolled_back && exit.is_none() && host.listening())
    })?;
    drop(port_holder);
    ensure(codes.len() == 4 && codes[0] == 75 && codes[3] == 75, || {
        format!("daemon exit codes {codes:?}, expected 75, two crashes, 75")
    })?;
    ensure(codes[1] != 0 && codes[2] != 0, || {
        format!("the crashes exited with {codes:?}")
    })?;
    assert_rolled_back(&host, context)
}

fn hold_port(host: &Host) -> Result<TcpListener> {
    let addr = format!("127.0.0.1:{}", host.port);
    wait_until("the port to be free", Duration::from_secs(15), || {
        TcpListener::bind(&addr).ok()
    })
}

fn assert_rolled_back(host: &Host, context: &Context) -> Result {
    let version = host.version()?;
    ensure(version.contains(INSTALLED), || {
        format!("exe reports `{version}` after the rollback")
    })?;
    ensure(
        host.sha()? == super::feed::sha256_hex(&read(&context.builds.installed.binary)?),
        || "the exe is not the old build again".to_owned(),
    )?;
    let record = host
        .record()
        .ok_or_else(|| fail("update-state.json is gone"))?;
    ensure(
        record["phase"] == "rolled_back" && record["to"] == NEXT,
        || format!("record: {record}"),
    )?;
    ensure(record["attempts"] == 3, || {
        format!("attempts: {}", record["attempts"])
    })?;
    ensure(
        record["reason"].as_str().is_some_and(|r| !r.is_empty()),
        || "no rollback reason".to_owned(),
    )?;
    ensure(!host.data.join("restore-pending.db").exists(), || {
        "restore-pending.db was not applied".to_owned()
    })?;
    ensure(!host.beside("kas.prev").exists(), || {
        "kas.prev was not moved back".to_owned()
    })?;
    // The skipped version is remembered: a later check offers nothing, although the feed has it.
    let check = wait_until(
        "a check that skips the rolled-back version",
        Duration::from_secs(30),
        || check_exits(host, 2),
    )?;
    ensure(check.text.contains(INSTALLED), || {
        format!("check said: {}", check.text)
    })?;
    // Once only: nothing changes while the old daemon keeps running.
    std::thread::sleep(Duration::from_secs(5));
    ensure(
        host.phase() == "rolled_back" && host.record().is_some_and(|r| r["attempts"] == 3),
        || "the rollback state changed again".to_owned(),
    )?;
    ensure(host.version()?.contains(INSTALLED), || {
        "the exe changed again".to_owned()
    })
}

/// `kas update --yes` with no daemon: backup and `applying` record; the next `kas serve` confirms.
pub(super) fn offline(context: &Context) -> Result {
    // A fresh host has no database yet: the update goes ahead with nothing to back up.
    let host = host_with_next(context, &context.builds.installed.binary)?;
    let done = host.update(&["--yes"], false)?.wait(UPDATE_TIMEOUT)?;
    assert_updated(&done)?;
    let record = host
        .record()
        .ok_or_else(|| fail("no update-state.json after the update"))?;
    ensure(
        record["phase"] == "applying" && record["attempts"] == 0 && record["to"] == NEXT,
        || format!("record: {record}"),
    )?;
    ensure(record["backup"] == "", || {
        format!("backup recorded for a host without a database: {record}")
    })?;
    ensure(host.version()?.contains(NEXT), || {
        "the exe was not swapped".to_owned()
    })?;
    let mut daemon = host.serve(false)?;
    host.wait_listening(Some(&mut daemon))?;
    assert_confirmed(&host, context, false)
}
