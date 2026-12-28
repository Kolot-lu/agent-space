//! Safe unpack of a project archive into a private temp directory.

use crate::archive::{self, ArchiveFormat, LinkPolicy, UnpackOptions};
use kas_app::{AppError, AppResult, ArchiveUnpacker, UnpackedArchive};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Unpacks `.agentspace` files with the shared size, ratio and path guards.
/// Links are refused, not skipped.
pub struct FsArchiveUnpacker {
    temp_root: PathBuf,
}

impl FsArchiveUnpacker {
    /// Unpacks under `temp_root`, which must exist.
    #[must_use]
    pub fn new(temp_root: PathBuf) -> Self {
        Self { temp_root }
    }

    /// Unpacks under the OS temp directory.
    #[must_use]
    pub fn in_system_temp() -> Self {
        Self::new(std::env::temp_dir())
    }

    fn fresh_dir(&self) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        self.temp_root
            .join(format!("kas-archive-{}-{nanos}-{n}", std::process::id()))
    }
}

#[async_trait::async_trait]
impl ArchiveUnpacker for FsArchiveUnpacker {
    async fn unpack(&self, source: &Path) -> AppResult<UnpackedArchive> {
        let (source, dest) = (source.to_path_buf(), self.fresh_dir());
        tokio::task::spawn_blocking(move || {
            match ArchiveFormat::detect(&source) {
                Ok(Some(ArchiveFormat::Zip)) => {}
                Ok(_) => {
                    return Err(AppError::Validation(
                        "Not a Kolot Agent Space archive".to_owned(),
                    ));
                }
                Err(err) => return Err(crate::attachment_unpack::map_archive_error(err)),
            }
            let options = UnpackOptions::default().links(LinkPolicy::Refuse);
            archive::unpack(&source, ArchiveFormat::Zip, &dest, &options)
                .map_err(crate::attachment_unpack::map_archive_error)?;
            Ok(UnpackedArchive::new(dest))
        })
        .await
        .map_err(|err| AppError::Runtime(format!("unpack archive join: {err}")))?
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn build(path: &Path, add: impl FnOnce(&mut zip::ZipWriter<std::fs::File>)) {
        let mut writer = zip::ZipWriter::new(std::fs::File::create(path).expect("file"));
        add(&mut writer);
        writer.finish().expect("finish");
    }

    async fn refused(add: impl FnOnce(&mut zip::ZipWriter<std::fs::File>)) -> AppError {
        let dir = tempfile::tempdir().expect("temp");
        let file = dir.path().join("a.agentspace");
        build(&file, add);
        let temp = dir.path().join("work");
        std::fs::create_dir_all(&temp).expect("work");
        let err = FsArchiveUnpacker::new(temp.clone())
            .unpack(&file)
            .await
            .expect_err("refused");
        assert_eq!(
            std::fs::read_dir(&temp).expect("dir").count(),
            0,
            "temp left"
        );
        err
    }

    #[tokio::test]
    async fn good_archive_unpacks_and_is_removed_on_drop() {
        let dir = tempfile::tempdir().expect("temp");
        let file = dir.path().join("a.agentspace");
        build(&file, |zip| {
            zip.start_file("manifest.json", SimpleFileOptions::default())
                .expect("start");
            zip.write_all(b"{}").expect("write");
        });
        let unpacked = FsArchiveUnpacker::new(dir.path().to_path_buf())
            .unpack(&file)
            .await
            .expect("unpack");
        let root = unpacked.dir().to_path_buf();
        assert!(root.join("manifest.json").is_file());
        drop(unpacked);
        assert!(!root.exists());
    }

    #[tokio::test]
    async fn escaping_entries_are_refused() {
        for name in ["../evil.txt", "/abs.txt"] {
            let err = refused(|zip| {
                zip.start_file(name, SimpleFileOptions::default())
                    .expect("start");
                zip.write_all(b"x").expect("write");
            })
            .await;
            assert!(matches!(err, AppError::Validation(_)), "{name}: {err}");
        }
    }

    #[tokio::test]
    async fn symlink_entry_is_refused() {
        let err = refused(|zip| {
            zip.add_symlink("link", "/etc/passwd", SimpleFileOptions::default())
                .expect("symlink");
        })
        .await;
        assert!(matches!(err, AppError::Validation(_)), "{err}");
    }
}
