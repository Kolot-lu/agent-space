//! Volume free/total bytes and same-device checks. No extra crates.

use super::size::device_id;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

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
///
/// Picks the disk whose mount point is the longest prefix of the canonical path.
/// Returns `(0, 0)` when the volume cannot be determined.
pub(super) fn volume_space(path: &Path) -> (u64, u64) {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return (0, 0);
    };
    let listed: Vec<(PathBuf, u64, u64)> = disks
        .iter()
        .map(|disk| {
            (
                disk.mount_point().to_path_buf(),
                disk.available_space(),
                disk.total_space(),
            )
        })
        .collect();
    space_from_disks(path, &listed)
}

/// Pure longest-mount-prefix lookup used by [`volume_space`].
pub(super) fn space_from_disks(path: &Path, disks: &[(PathBuf, u64, u64)]) -> (u64, u64) {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let canonical = normalize_canonical_path(&canonical);
    let mut best: Option<(usize, u64, u64)> = None;
    for (mount, free, total) in disks {
        if !canonical.starts_with(mount) {
            continue;
        }
        let len = mount.as_os_str().len();
        if best.is_none_or(|(best_len, _, _)| len > best_len) {
            best = Some((len, *free, *total));
        }
    }
    best.map_or((0, 0), |(_, free, total)| (free, total))
}

/// Strips a Windows verbatim disk prefix (`\\?\C:`) so mount matching works.
///
/// A no-op when the path is not a verbatim drive path (including every Unix path).
pub(super) fn normalize_canonical_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let bytes = text.as_bytes();
    if bytes.len() >= 6
        && bytes.starts_with(br"\\?\")
        && bytes[4].is_ascii_alphabetic()
        && bytes[5] == b':'
    {
        return PathBuf::from(&text[4..]);
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::{normalize_canonical_path, space_from_disks};
    use kas_domain::test_support::abs_path;
    use std::path::PathBuf;

    #[test]
    fn longest_mount_prefix_wins() {
        let root = abs_path("kas-vol");
        let data = root.join("Data");
        let nested = data.join("project");
        let other = root.join("Other");
        let disks = vec![
            (root.clone(), 10, 100),
            (data, 20, 200),
            (other.clone(), 30, 300),
        ];
        assert_eq!(space_from_disks(&nested, &disks), (20, 200));
        assert_eq!(space_from_disks(&other.join("x"), &disks), (30, 300));
        assert_eq!(space_from_disks(&root.join("usr"), &disks), (10, 100));
        assert_eq!(space_from_disks(&PathBuf::from("relative"), &[]), (0, 0));
    }

    #[test]
    fn strips_windows_verbatim_disk_prefix() {
        let verbatim = PathBuf::from(r"\\?\C:\work\proj");
        assert_eq!(
            normalize_canonical_path(&verbatim),
            PathBuf::from(r"C:\work\proj")
        );
        let mount = PathBuf::from(r"C:\");
        assert_eq!(normalize_canonical_path(&mount), mount);
        let unix = PathBuf::from("/Volumes/Data/project");
        assert_eq!(normalize_canonical_path(&unix), unix);
    }
}
