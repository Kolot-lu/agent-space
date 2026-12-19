//! Volume free/total bytes and same-device checks. No extra crates.

use super::size::device_id;
use std::path::Path;

/// True when both paths exist and sit on different devices.
pub(super) fn different_volume(a: &Path, b: &Path) -> bool {
    match (device_of(a), device_of(b)) {
        (Some(left), Some(right)) => left != right,
        _ => false,
    }
}

fn device_of(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    Some(device_id(&meta))
}

/// Free and total bytes of the volume that holds `path`.
pub(super) fn volume_space(path: &Path) -> (u64, u64) {
    #[cfg(unix)]
    {
        unix_df(path).unwrap_or_default()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        (0, 0)
    }
}

#[cfg(unix)]
fn unix_df(path: &Path) -> Option<(u64, u64)> {
    let output = std::process::Command::new("df")
        .arg("-kP")
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    let data = stdout.lines().nth(1)?;
    let mut cols = data.split_whitespace();
    cols.next()?;
    let total_k: u64 = cols.next()?.parse().ok()?;
    cols.next()?;
    let free_k: u64 = cols.next()?.parse().ok()?;
    Some((free_k.saturating_mul(1024), total_k.saturating_mul(1024)))
}
