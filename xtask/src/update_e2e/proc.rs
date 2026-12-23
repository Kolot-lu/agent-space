//! Installed copies of the daemon, the processes started from them and the files they leave behind.

use super::feed::sha256_hex;
use super::{Result, fail, io_error};
use std::fs::{self, File};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// Bearer token every test daemon accepts.
const TOKEN: &str = "update-e2e-token";
const POLL: Duration = Duration::from_millis(100);

/// Name of the daemon executable on this OS.
pub(super) fn exe_name() -> &'static str {
    if cfg!(windows) { "kas.exe" } else { "kas" }
}

/// Repeats `probe` until it returns a value; fails with `what` after `timeout`.
pub(super) fn wait_until<T>(
    what: &str,
    timeout: Duration,
    mut probe: impl FnMut() -> Option<T>,
) -> Result<T> {
    let started = Instant::now();
    loop {
        if let Some(value) = probe() {
            return Ok(value);
        }
        if started.elapsed() > timeout {
            return Err(fail(format!(
                "timed out after {}s waiting for {what}",
                timeout.as_secs()
            )));
        }
        std::thread::sleep(POLL);
    }
}

/// A daemon child that is killed (and reaped) when dropped.
struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A command line run to completion or in the background, output kept in a log file.
pub(super) struct Running {
    child: Guard,
    log: PathBuf,
}

/// Exit code and output of a finished command.
pub(super) struct Done {
    pub(super) code: Option<i32>,
    pub(super) text: String,
}

impl Running {
    /// The result once the process has ended.
    pub(super) fn finished(&mut self) -> Option<Done> {
        let status = self.child.0.try_wait().ok().flatten()?;
        Some(Done {
            code: status.code(),
            text: fs::read_to_string(&self.log).unwrap_or_default(),
        })
    }

    /// The last lines the process printed.
    pub(super) fn log_tail(&self) -> String {
        let text = fs::read_to_string(&self.log).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(40)..].join("\n")
    }

    /// Waits for the process to end; kills it when `timeout` passes.
    pub(super) fn wait(mut self, timeout: Duration) -> Result<Done> {
        let started = Instant::now();
        loop {
            if let Some(done) = self.finished() {
                return Ok(done);
            }
            if started.elapsed() > timeout {
                return Err(fail(format!(
                    "a command did not finish within {}s; its output:\n{}",
                    timeout.as_secs(),
                    self.log_tail()
                )));
            }
            std::thread::sleep(POLL);
        }
    }
}

/// An installed daemon: a folder with the executable, plus a data folder, a port and a feed.
pub(super) struct Host {
    exe: PathBuf,
    pub(super) data: PathBuf,
    pub(super) port: u16,
    feed: String,
    logs: PathBuf,
    runs: std::cell::Cell<u32>,
    // Folders go last: they are removed after the processes have been stopped.
    _work: TempDir,
}

impl Host {
    /// Copies `binary` to a fresh install folder.
    pub(super) fn new(binary: &Path, feed: &str) -> Result<Self> {
        let work = tempfile::Builder::new()
            .prefix("kas-update-e2e-")
            .tempdir()
            .map_err(io_error)?;
        let bin = work.path().join("bin");
        let (data, logs) = (work.path().join("data"), work.path().join("logs"));
        for dir in [&bin, &data, &logs] {
            fs::create_dir_all(dir).map_err(io_error)?;
        }
        let exe = bin.join(exe_name());
        fs::copy(binary, &exe).map_err(io_error)?;
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .map_err(io_error)?
            .port();
        Ok(Self {
            exe,
            data,
            port,
            feed: feed.to_owned(),
            logs,
            runs: std::cell::Cell::new(0),
            _work: work,
        })
    }

    /// A file next to the executable (`kas.prev`, `.kas.new`) with the OS-specific suffix.
    pub(super) fn beside(&self, stem: &str) -> PathBuf {
        let name = if cfg!(windows) {
            format!("{stem}.exe")
        } else {
            stem.to_owned()
        };
        self.exe.with_file_name(name)
    }

    pub(super) fn sha(&self) -> Result<String> {
        Ok(sha256_hex(&fs::read(&self.exe).map_err(io_error)?))
    }

    fn start(&self, args: &[&str], supervised: bool) -> Result<Running> {
        let n = self.runs.get();
        self.runs.set(n + 1);
        let log = self.logs.join(format!("run-{n}.log"));
        let file = File::create(&log).map_err(io_error)?;
        let mut command = Command::new(&self.exe);
        command
            .args(args)
            .env("KAS_UPDATE_FEED", &self.feed)
            .env_remove("KAS_UI_TOKEN")
            .env_remove("KAS_SUPERVISED")
            .stdin(Stdio::null())
            .stdout(file.try_clone().map_err(io_error)?)
            .stderr(file);
        if supervised {
            command.arg("--supervised");
        }
        let child = command.spawn().map_err(io_error)?;
        Ok(Running {
            child: Guard(child),
            log,
        })
    }

    /// `kas serve` on this host's data folder and port.
    pub(super) fn serve(&self, supervised: bool) -> Result<Running> {
        let (data, bind) = (self.data.to_string_lossy(), self.bind());
        let args = [
            "serve",
            "--data-dir",
            &data,
            "--bind",
            &bind,
            "--token",
            TOKEN,
        ];
        if supervised {
            self.start(&args, true)
        } else {
            self.start(&args, false)
        }
    }

    /// `kas update <flags>`; `with_daemon` lets it find the running daemon.
    pub(super) fn update(&self, flags: &[&str], with_daemon: bool) -> Result<Running> {
        let (data, bind) = (self.data.to_string_lossy(), self.bind());
        let mut args = vec!["update", "--data-dir", &data, "--bind", &bind];
        if with_daemon {
            args.extend(["--token", TOKEN]);
        }
        args.extend_from_slice(flags);
        self.start(&args, false)
    }

    /// `<exe> --version`, the first line.
    pub(super) fn version(&self) -> Result<String> {
        let done = self
            .start(&["--version"], false)?
            .wait(Duration::from_secs(20))?;
        Ok(done.text.lines().next().unwrap_or("").to_owned())
    }

    fn bind(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Whether something accepts connections on the daemon port.
    pub(super) fn listening(&self) -> bool {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
    }

    /// Waits for the daemon port to answer; `daemon` is watched so a crash ends the wait early.
    pub(super) fn wait_listening(&self, mut daemon: Option<&mut Running>) -> Result<()> {
        wait_until("the daemon to listen", Duration::from_secs(60), || {
            if let Some(done) = daemon.as_mut().and_then(|d| d.finished()) {
                return Some(Err(fail(format!(
                    "the daemon exited ({:?}) before it listened:\n{}",
                    done.code, done.text
                ))));
            }
            self.listening().then_some(Ok(()))
        })?
    }

    /// The `update-state.json` record, when there is one.
    pub(super) fn record(&self) -> Option<serde_json::Value> {
        let text = fs::read_to_string(self.data.join("update-state.json")).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub(super) fn phase(&self) -> String {
        self.record()
            .and_then(|record| Some(record.get("phase")?.as_str()?.to_owned()))
            .unwrap_or_default()
    }

    /// Names of the files in `<data>/backups` that carry `reason` in their name.
    pub(super) fn backups(&self, reason: &str) -> Vec<String> {
        let entries = fs::read_dir(self.data.join("backups"))
            .into_iter()
            .flatten();
        entries
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(reason))
            .collect()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        stop_windows_processes(&self.exe);
    }
}

/// Windows daemons restart themselves as detached processes nobody holds a handle to.
fn stop_windows_processes(exe: &Path) {
    if !cfg!(windows) {
        return;
    }
    let script = format!(
        "Get-Process | Where-Object {{ $_.Path -eq '{}' }} | Stop-Process -Force",
        exe.display()
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
