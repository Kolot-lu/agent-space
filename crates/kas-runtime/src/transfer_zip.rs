//! Zip a folder into a part file: regular files and folders only, streamed to disk.

use kas_app::{AppError, AppResult, ZipSummary};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const GIB: u64 = 1024 * 1024 * 1024;

struct Walk<'a> {
    zip: ZipWriter<BufWriter<File>>,
    out: &'a Path,
    limit: u64,
    source_bytes: u64,
    summary: ZipSummary,
}

/// Writes `dir` into `part` under a top-level folder named like `dir`.
pub(crate) fn zip_blocking(dir: &Path, part: &Path, limit: u64) -> AppResult<ZipSummary> {
    if let Some(parent) = part.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| crate::transfer_files::io("create partial dir", parent, &err))?;
    }
    let file =
        File::create(part).map_err(|err| crate::transfer_files::io("create zip", part, &err))?;
    let mut walk = Walk {
        zip: ZipWriter::new(BufWriter::new(file)),
        out: part,
        limit,
        source_bytes: 0,
        summary: ZipSummary {
            files: 0,
            skipped_links: 0,
        },
    };
    let top = dir
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("folder")
        .to_owned();
    walk.add_dir(dir, &top)?;
    let mut inner = walk.zip.finish().map_err(|err| zip_error(&err))?;
    std::io::Write::flush(&mut inner)
        .map_err(|err| crate::transfer_files::io("flush zip", part, &err))?;
    Ok(walk.summary)
}

impl Walk<'_> {
    fn add_dir(&mut self, dir: &Path, name: &str) -> AppResult<()> {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        self.zip
            .add_directory(format!("{name}/"), options)
            .map_err(|err| zip_error(&err))?;
        let mut entries: Vec<_> = fs::read_dir(dir)
            .map_err(|err| crate::transfer_files::io("read folder", dir, &err))?
            .collect::<Result<_, _>>()
            .map_err(|err| crate::transfer_files::io("read folder", dir, &err))?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let child = format!("{name}/{}", entry.file_name().to_string_lossy());
            let kind = fs::symlink_metadata(&path)
                .map_err(|err| crate::transfer_files::io("stat", &path, &err))?
                .file_type();
            if kind.is_dir() {
                self.add_dir(&path, &child)?;
            } else if kind.is_file() {
                self.add_file(&path, &child, options)?;
            } else {
                self.summary.skipped_links += 1;
            }
        }
        Ok(())
    }

    fn add_file(&mut self, path: &Path, name: &str, options: SimpleFileOptions) -> AppResult<()> {
        let len = fs::metadata(path)
            .map_err(|err| crate::transfer_files::io("stat", path, &err))?
            .len();
        self.source_bytes = self.source_bytes.saturating_add(len);
        self.check_limit()?;
        let mut input =
            File::open(path).map_err(|err| crate::transfer_files::io("open", path, &err))?;
        self.zip
            .start_file(name, options)
            .map_err(|err| zip_error(&err))?;
        std::io::copy(&mut input, &mut self.zip)
            .map_err(|err| crate::transfer_files::io("zip", path, &err))?;
        self.summary.files += 1;
        // The zip may be smaller or (for stored data) larger than its sources: check what is on disk.
        let written = fs::metadata(self.out).map_or(0, |meta| meta.len());
        if written > self.limit {
            return Err(too_large(written));
        }
        Ok(())
    }

    fn check_limit(&self) -> AppResult<()> {
        if self.source_bytes > self.limit {
            return Err(too_large(self.source_bytes));
        }
        Ok(())
    }
}

fn too_large(bytes: u64) -> AppError {
    let gb = bytes.div_ceil(GIB);
    AppError::Validation(format!("Folder is too large ({gb} GB). The limit is 2 GB."))
}

fn zip_error(err: &zip::result::ZipError) -> AppError {
    AppError::Runtime(format!("zip folder: {err}"))
}
