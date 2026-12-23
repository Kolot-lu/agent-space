//! One headless Chrome run: arguments, a throwaway profile folder, a timeout.

use crate::kill_tree;
use kas_app::{AppError, AppResult};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::process::Command;

/// How long one capture may take.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(20);
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

/// A fresh folder for the browser profile and the shot; removed on drop.
pub(crate) struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    /// Creates the folder under the system temp folder.
    pub(crate) fn create() -> AppResult<Self> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let name = format!(
            "kas-shot-{}-{stamp}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        );
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir(&dir)
            .map_err(|err| AppError::Runtime(format!("create screenshot folder: {err}")))?;
        Ok(Self { dir })
    }

    pub(crate) fn profile(&self) -> PathBuf {
        self.dir.join("profile")
    }

    pub(crate) fn shot(&self) -> PathBuf {
        self.dir.join("shot.png")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The browser arguments for one shot.
pub(crate) fn args(
    url: &str,
    size: (u32, u32),
    wait_ms: u32,
    profile: &Path,
    shot: &Path,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--no-first-run",
        "--no-default-browser-check",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    let mut user_dir = OsString::from("--user-data-dir=");
    user_dir.push(profile);
    args.push(user_dir);
    args.push(format!("--window-size={},{}", size.0, size.1).into());
    args.push(format!("--virtual-time-budget={wait_ms}").into());
    let mut screenshot = OsString::from("--screenshot=");
    screenshot.push(shot);
    args.push(screenshot);
    args.push(url.into());
    args
}

/// Runs `browser` with `args`, waits at most `timeout` and returns the PNG at `shot`.
pub(crate) async fn run(
    browser: &Path,
    args: &[OsString],
    shot: &Path,
    timeout: Duration,
) -> AppResult<Vec<u8>> {
    let mut command = Command::new(browser);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|err| AppError::Runtime(format!("start the browser: {err}")))?;
    let pid = child.id();
    match tokio::time::timeout(timeout, child.wait()).await {
        Ok(Ok(_)) => {}
        Ok(Err(err)) => return Err(AppError::Runtime(format!("browser failed: {err}"))),
        Err(_) => {
            if let Some(pid) = pid {
                let _ = kill_tree(pid).await;
            }
            let _ = child.kill().await;
            return Err(AppError::Runtime(format!(
                "Screenshot timed out after {} s",
                timeout.as_secs()
            )));
        }
    }
    read_png(shot)
}

fn read_png(shot: &Path) -> AppResult<Vec<u8>> {
    let bytes = std::fs::read(shot).map_err(|_| {
        AppError::Runtime("The page did not load, so no screenshot was written.".into())
    })?;
    if bytes.starts_with(&PNG_MAGIC) {
        Ok(bytes)
    } else {
        Err(AppError::Runtime(
            "The browser wrote a file that is not a PNG image.".into(),
        ))
    }
}
