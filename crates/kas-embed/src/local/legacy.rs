//! Full-precision Gemma files left in the shared model cache by older builds.
//!
//! The 4-bit model lives in the same Hugging Face repo folder as the old full-precision one,
//! so these files are counted out of download progress and removed once the new model loads.

use std::path::{Path, PathBuf};

/// Snapshot file names of the full-precision graph and its external weights.
const LEGACY_NAMES: [&str; 2] = ["model.onnx", "model.onnx_data"];

/// Snapshot entries (symlinks into `blobs/`, or plain files) of the old full-precision model.
fn legacy_entries(folder: &Path) -> Vec<PathBuf> {
    let Ok(snapshots) = std::fs::read_dir(folder.join("snapshots")) else {
        return Vec::new();
    };
    snapshots
        .flatten()
        .flat_map(|snapshot| {
            LEGACY_NAMES
                .iter()
                .map(move |name| snapshot.path().join("onnx").join(name))
        })
        .filter(|path| path.symlink_metadata().is_ok())
        .collect()
}

/// Bytes the old full-precision files occupy in `folder`.
pub(super) fn legacy_bytes(folder: &Path) -> u64 {
    legacy_entries(folder)
        .iter()
        .filter_map(|path| std::fs::metadata(path).ok())
        .fold(0_u64, |sum, meta| sum.saturating_add(meta.len()))
}

/// Deletes the old full-precision files (and the blobs their links point to).
///
/// Failures are logged and ignored: the files are only wasted disk space.
pub(super) fn remove_legacy(folder: &Path) {
    for entry in legacy_entries(folder) {
        let blob = std::fs::canonicalize(&entry).ok();
        if let Err(error) = std::fs::remove_file(&entry) {
            tracing::warn!(%error, "could not remove an old embedding model file");
            continue;
        }
        if let Some(blob) = blob.filter(|blob| *blob != entry)
            && let Err(error) = std::fs::remove_file(&blob)
        {
            tracing::warn!(%error, "could not remove an old embedding model blob");
        }
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::{legacy_bytes, remove_legacy};
    use std::path::Path;

    fn link(folder: &Path, name: &str, blob: &str, len: usize) {
        let blobs = folder.join("blobs");
        let onnx = folder.join("snapshots").join("rev").join("onnx");
        std::fs::create_dir_all(&blobs).expect("blobs");
        std::fs::create_dir_all(&onnx).expect("onnx");
        std::fs::write(blobs.join(blob), vec![0_u8; len]).expect("blob");
        std::os::unix::fs::symlink(blobs.join(blob), onnx.join(name)).expect("link");
    }

    #[test]
    fn removes_only_full_precision_files() {
        let dir = tempfile::tempdir().expect("dir");
        let folder = dir.path();
        link(folder, "model.onnx", "a", 3);
        link(folder, "model.onnx_data", "b", 7);
        link(folder, "model_q4.onnx", "c", 5);
        assert_eq!(legacy_bytes(folder), 10);
        remove_legacy(folder);
        assert_eq!(legacy_bytes(folder), 0);
        assert!(folder.join("blobs").join("c").exists());
        assert!(folder.join("snapshots/rev/onnx/model_q4.onnx").exists());
        assert!(!folder.join("blobs").join("a").exists());
        assert!(!folder.join("blobs").join("b").exists());
    }

    #[test]
    fn missing_folder_is_a_no_op() {
        let dir = tempfile::tempdir().expect("dir");
        let folder = dir.path().join("none");
        assert_eq!(legacy_bytes(&folder), 0);
        remove_legacy(&folder);
    }
}
