//! [`ArchiveReader`]: reads an archive that was already unpacked safely.
//!
//! Zip paths are never parsed here; only the manifest's own relative names are
//! used, and each is checked to stay inside the unpack directory.

use super::manifest;
use kas_app::{
    AppError, AppResult, ArchiveManifest, ArchiveSource, MANIFEST_FILE, ManifestProject,
    ProjectScan,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};

const READ_BUF: usize = 64 * 1024;

/// Reads manifests, checksums and entity lines from an unpacked directory.
#[derive(Debug, Clone, Copy, Default)]
pub struct ArchiveReader;

impl ArchiveReader {
    /// Builds a reader.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl ArchiveSource for ArchiveReader {
    async fn read_manifest(&self, dir: &Path) -> AppResult<ArchiveManifest> {
        let path = dir.join(MANIFEST_FILE);
        blocking(move || {
            let bytes = std::fs::read(&path)
                .map_err(|_| AppError::Validation("archive has no manifest.json".to_owned()))?;
            manifest::from_bytes(&bytes)
        })
        .await
    }

    async fn verify(&self, dir: &Path, manifest: &ArchiveManifest) -> AppResult<()> {
        let (dir, manifest) = (dir.to_path_buf(), manifest.clone());
        blocking(move || {
            for project in &manifest.projects {
                for (file, entry) in &project.entities {
                    let path = entity_path(&dir, project, file)?;
                    let actual = file_sha256(&path)
                        .map_err(|_| mismatch(project, file, "is missing or unreadable"))?;
                    if actual != entry.sha256 {
                        return Err(mismatch(project, file, "does not match its checksum"));
                    }
                }
            }
            Ok(())
        })
        .await
    }

    async fn scan_project(&self, dir: &Path, project: &ManifestProject) -> AppResult<ProjectScan> {
        let (dir, project) = (dir.to_path_buf(), project.clone());
        blocking(move || scan(&dir, &project)).await
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| AppError::Runtime(format!("archive read join: {err}")))?
}

fn mismatch(project: &ManifestProject, file: &str, what: &str) -> AppError {
    AppError::Validation(format!("archive file {}{file} {what}", project.dir))
}

fn is_plain_relative(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('\\')
        && Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

pub(super) fn entity_path(
    root: &Path,
    project: &ManifestProject,
    file: &str,
) -> AppResult<PathBuf> {
    if !is_plain_relative(&project.dir) || !is_plain_relative(file) {
        return Err(AppError::Validation(format!(
            "archive names an unsafe path: {}{file}",
            project.dir
        )));
    }
    Ok(root.join(&project.dir).join(file))
}

fn file_sha256(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; READ_BUF];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            return Ok(hex::encode(hasher.finalize()));
        }
        hasher.update(&buf[..read]);
    }
}

fn scan(root: &Path, project: &ManifestProject) -> AppResult<ProjectScan> {
    let mut out = ProjectScan::default();
    for file in project.entities.keys().filter(|f| is_line_file(f)) {
        let path = entity_path(root, project, file)?;
        let reader = BufReader::new(
            File::open(&path)
                .map_err(|err| AppError::Runtime(format!("open {}: {err}", path.display())))?,
        );
        let mut version = 0;
        for (index, line) in reader.lines().enumerate() {
            let line = line.map_err(|err| AppError::Runtime(format!("read {file}: {err}")))?;
            let parsed: Value = serde_json::from_str(&line)
                .map_err(|err| AppError::Validation(format!("{file} line {}: {err}", index + 1)))?;
            let (Some(v), Some(data)) =
                (parsed.get("v").and_then(Value::as_u64), parsed.get("data"))
            else {
                return Err(AppError::Validation(format!(
                    "{file} line {} is not a versioned row",
                    index + 1
                )));
            };
            version = version.max(u32::try_from(v).unwrap_or(u32::MAX));
            collect_secrets(data, &mut out.secret_refs);
            if file == "project.json" {
                out.project = data.clone();
            }
        }
        if version > 0 {
            out.versions.insert(file.clone(), version);
        }
    }
    Ok(out)
}

fn is_line_file(file: &str) -> bool {
    let carried = file.starts_with("skills/") || file.starts_with("attachments/");
    !carried
        && (file == "project.json"
            || Path::new(file)
                .extension()
                .is_some_and(|ext| ext == "jsonl"))
}

pub(super) fn collect_secrets(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let (1, Some(Value::String(name))) = (map.len(), map.get("$secret")) {
                names.insert(name.clone());
            } else {
                map.values().for_each(|item| collect_secrets(item, names));
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_secrets(item, names)),
        _ => {}
    }
}
