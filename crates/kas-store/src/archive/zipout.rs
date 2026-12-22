//! Zip entry helper of the archive writer, plus the attachment and skill file entries.

use super::entities::pairs;
use crate::db::Db;
use crate::error::StoreError;
use kas_app::EntityEntry;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const COPY_BUF: usize = 64 * 1024;

/// Copies attachment bytes as `attachments/<sha256>`; missing files are skipped.
pub(super) fn write_blobs<W: Write + Seek>(
    db: &Db,
    zip: &mut ZipWriter<W>,
    project: &str,
    dir: &str,
    entities: &mut BTreeMap<String, EntityEntry>,
) -> Result<(), StoreError> {
    let Some(data_dir) = db.data_dir() else {
        return Ok(());
    };
    let files: Vec<(String, String)> = pairs(
        &*db.lock()?,
        "SELECT DISTINCT sha256, name FROM attachments WHERE project_id = ?1 ORDER BY sha256",
        project,
    )?;
    for (sha, name) in files {
        let source = blob_path(data_dir, project, &sha, &name);
        let key = format!("attachments/{sha}");
        if entities.contains_key(&key) {
            continue;
        }
        let Ok(mut input) = File::open(&source) else {
            continue;
        };
        add_file(zip, dir, key, &mut input, entities)?;
    }
    Ok(())
}

/// Stores one file as the entry `<dir><key>` and records its hash.
fn add_file<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    dir: &str,
    key: String,
    input: &mut File,
    entities: &mut BTreeMap<String, EntityEntry>,
) -> Result<(), StoreError> {
    let mut entry = Entry::begin(zip, &format!("{dir}{key}"))?;
    entry.copy_from(input)?;
    entities.insert(key, entry.finish(1));
    Ok(())
}

/// Copies the files of each project skill as `skills/<name>/<relative path>`.
/// Symlinks and `.git` folders are left out; a skill without a folder is skipped.
pub(super) fn write_skills<W: Write + Seek>(
    db: &Db,
    zip: &mut ZipWriter<W>,
    project: &str,
    dir: &str,
    root: &Path,
    entities: &mut BTreeMap<String, EntityEntry>,
) -> Result<(), StoreError> {
    let names: Vec<String> = {
        let conn = db.lock()?;
        let mut stmt =
            conn.prepare("SELECT name FROM skills WHERE project_id = ?1 ORDER BY name")?;
        let rows = stmt.query_map([project], |row| row.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    for name in names {
        let base = root.join(&name);
        let mut files = Vec::new();
        collect_files(&base, Path::new(""), &mut files)?;
        for relative in files {
            let key = format!(
                "skills/{name}/{}",
                relative.to_string_lossy().replace('\\', "/")
            );
            let mut input = File::open(base.join(&relative))?;
            add_file(zip, dir, key, &mut input, entities)?;
        }
    }
    Ok(())
}

/// Regular files under `base/relative`, sorted, without symlinks and `.git`.
fn collect_files(base: &Path, relative: &Path, out: &mut Vec<PathBuf>) -> Result<(), StoreError> {
    let Ok(listing) = std::fs::read_dir(base.join(relative)) else {
        return Ok(());
    };
    let mut names: Vec<_> = listing.filter_map(Result::ok).collect();
    names.sort_by_key(std::fs::DirEntry::file_name);
    for item in names {
        let kind = item.file_type()?;
        let next = relative.join(item.file_name());
        if kind.is_symlink() || item.file_name() == ".git" {
            continue;
        }
        if kind.is_dir() {
            collect_files(base, &next, out)?;
        } else if kind.is_file() {
            out.push(next);
        }
    }
    Ok(())
}

fn blob_path(data_dir: &Path, project: &str, sha: &str, name: &str) -> PathBuf {
    data_dir
        .join("projects")
        .join(project)
        .join("attachments")
        .join(sha)
        .join(name)
}

pub(super) fn entry_options() -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true)
}

/// One open zip entry whose bytes are hashed while they are written.
pub(super) struct Entry<'a, W: Write + Seek> {
    zip: &'a mut ZipWriter<W>,
    hasher: Sha256,
}

impl<'a, W: Write + Seek> Entry<'a, W> {
    pub(super) fn begin(zip: &'a mut ZipWriter<W>, name: &str) -> Result<Self, StoreError> {
        zip.start_file(name, entry_options())?;
        Ok(Self {
            zip,
            hasher: Sha256::new(),
        })
    }

    pub(super) fn raw(&mut self, bytes: &[u8]) -> Result<(), StoreError> {
        self.hasher.update(bytes);
        self.zip.write_all(bytes)?;
        Ok(())
    }

    /// Streams a whole file into the entry.
    pub(super) fn copy_from(&mut self, input: &mut impl Read) -> Result<(), StoreError> {
        let mut buf = vec![0_u8; COPY_BUF];
        loop {
            let read = input.read(&mut buf)?;
            if read == 0 {
                return Ok(());
            }
            self.raw(&buf[..read])?;
        }
    }

    pub(super) fn line(&mut self, data: &Value) -> Result<(), StoreError> {
        let mut bytes = br#"{"v":1,"data":"#.to_vec();
        serde_json::to_writer(&mut bytes, data)?;
        bytes.extend_from_slice(b"}\n");
        self.raw(&bytes)
    }

    pub(super) fn finish(self, rows: u64) -> EntityEntry {
        EntityEntry {
            rows,
            sha256: hex::encode(self.hasher.finalize()),
        }
    }
}
