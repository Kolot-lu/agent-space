//! [`ArchiveWriter`]: streams projects from SQLite into a zip file.

use super::entities::{project_row, specs_for, stream_rows};
use super::manifest;
use super::scrub::Scrub;
use crate::db::Db;
use crate::error::StoreError;
use kas_app::{
    ARCHIVE_FORMAT, ARCHIVE_FORMAT_VERSION, AppResult, ArchiveManifest, ArchivePlan,
    ArchiveProject, ArchiveSink, EntityEntry, ExportProgress, MANIFEST_FILE, ManifestProject,
    ProgressFn,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const PROGRESS_EVERY: u64 = 200;
const COPY_BUF: usize = 64 * 1024;

/// Writes `.agentspace` files from the shared store connection.
#[derive(Clone)]
pub struct ArchiveWriter {
    db: Db,
}

impl ArchiveWriter {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl ArchiveSink for ArchiveWriter {
    async fn write(
        &self,
        plan: &ArchivePlan,
        progress: ProgressFn<'_>,
    ) -> AppResult<ArchiveManifest> {
        let (tx, mut rx) = unbounded_channel();
        let (db, plan) = (self.db.clone(), plan.clone());
        let mut task = tokio::task::spawn_blocking(move || run(&db, &plan, &tx));
        let result = loop {
            tokio::select! {
                Some(event) = rx.recv() => progress(event),
                done = &mut task => break done,
            }
        };
        while let Ok(event) = rx.try_recv() {
            progress(event);
        }
        result.map_err(StoreError::from)?.map_err(Into::into)
    }
}

fn run(
    db: &Db,
    plan: &ArchivePlan,
    tx: &UnboundedSender<ExportProgress>,
) -> Result<ArchiveManifest, StoreError> {
    let file = File::create(&plan.path)?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let mut projects = Vec::with_capacity(plan.projects.len());
    for project in &plan.projects {
        projects.push(write_project(db, &mut zip, plan, project, tx)?);
    }
    let manifest = ArchiveManifest {
        format: ARCHIVE_FORMAT.to_owned(),
        format_version: ARCHIVE_FORMAT_VERSION,
        app_version: plan.app_version.clone(),
        exported_at: plan.exported_at.clone(),
        source: plan.source.clone(),
        kind: "projects".to_owned(),
        projects,
        options: plan.options,
    };
    let bytes =
        manifest::to_bytes(&manifest).map_err(|err| StoreError::Internal(err.to_string()))?;
    zip.start_file(MANIFEST_FILE, entry_options())?;
    zip.write_all(&bytes)?;
    zip.finish()?.flush()?;
    Ok(manifest)
}

fn write_project<W: Write + Seek>(
    db: &Db,
    zip: &mut ZipWriter<W>,
    plan: &ArchivePlan,
    project: &ArchiveProject,
    tx: &UnboundedSender<ExportProgress>,
) -> Result<ManifestProject, StoreError> {
    let id = project.id.to_string();
    let dir = format!("projects/{id}/");
    let scrub = Scrub::new(project.redactor.as_deref(), secret_names(db, &id)?);
    let mut entities = BTreeMap::new();
    let progress = |entity: &str, rows: u64| {
        let _ = tx.send(ExportProgress {
            project: project.id,
            entity: entity.to_owned(),
            rows,
        });
    };
    let mut head = {
        let conn = db.lock()?;
        project_row(&conn, &id)?
    }
    .ok_or_else(|| StoreError::Internal(format!("project {id} not found")))?;
    scrub.apply("project.json", &mut head);
    let mut entry = Entry::begin(zip, &format!("{dir}project.json"))?;
    entry.line(&head)?;
    entities.insert("project.json".to_owned(), entry.finish(1));
    progress("project.json", 1);
    for spec in specs_for(plan.options) {
        let mut entry = Entry::begin(zip, &format!("{dir}{}", spec.file))?;
        let conn = db.lock()?;
        let mut done = 0;
        let rows = stream_rows(&conn, spec, &id, &mut |mut data| {
            scrub.apply(spec.file, &mut data);
            entry.line(&data)?;
            done += 1;
            if done % PROGRESS_EVERY == 0 {
                progress(spec.file, done);
            }
            Ok(())
        })?;
        drop(conn);
        entities.insert(spec.file.to_owned(), entry.finish(rows));
        progress(spec.file, rows);
    }
    if plan.options.include_attachments {
        write_blobs(db, zip, &id, &dir, &mut entities)?;
    }
    Ok(ManifestProject {
        id,
        name: project.name.clone(),
        dir,
        entities,
    })
}

fn secret_names(db: &Db, project: &str) -> Result<BTreeMap<String, String>, StoreError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare("SELECT id, name FROM secrets WHERE project_id = ?1")?;
    let rows = stmt.query_map([project], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Copies attachment bytes as `attachments/<sha256>`; missing files are skipped.
fn write_blobs<W: Write + Seek>(
    db: &Db,
    zip: &mut ZipWriter<W>,
    project: &str,
    dir: &str,
    entities: &mut BTreeMap<String, EntityEntry>,
) -> Result<(), StoreError> {
    let Some(data_dir) = db.data_dir() else {
        return Ok(());
    };
    let files: Vec<(String, String)> = {
        let conn = db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT DISTINCT sha256, name FROM attachments WHERE project_id = ?1 ORDER BY sha256",
        )?;
        let rows = stmt.query_map([project], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for (sha, name) in files {
        let source = blob_path(data_dir, project, &sha, &name);
        let key = format!("attachments/{sha}");
        if entities.contains_key(&key) {
            continue;
        }
        let Ok(mut input) = File::open(&source) else {
            continue;
        };
        let mut entry = Entry::begin(zip, &format!("{dir}{key}"))?;
        let mut buf = vec![0_u8; COPY_BUF];
        loop {
            let read = input.read(&mut buf)?;
            if read == 0 {
                break;
            }
            entry.raw(&buf[..read])?;
        }
        entities.insert(key, entry.finish(1));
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

fn entry_options() -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true)
}

/// One open zip entry whose bytes are hashed while they are written.
struct Entry<'a, W: Write + Seek> {
    zip: &'a mut ZipWriter<W>,
    hasher: Sha256,
}

impl<'a, W: Write + Seek> Entry<'a, W> {
    fn begin(zip: &'a mut ZipWriter<W>, name: &str) -> Result<Self, StoreError> {
        zip.start_file(name, entry_options())?;
        Ok(Self {
            zip,
            hasher: Sha256::new(),
        })
    }

    fn raw(&mut self, bytes: &[u8]) -> Result<(), StoreError> {
        self.hasher.update(bytes);
        self.zip.write_all(bytes)?;
        Ok(())
    }

    fn line(&mut self, data: &Value) -> Result<(), StoreError> {
        let mut bytes = br#"{"v":1,"data":"#.to_vec();
        serde_json::to_writer(&mut bytes, data)?;
        bytes.extend_from_slice(b"}\n");
        self.raw(&bytes)
    }

    fn finish(self, rows: u64) -> EntityEntry {
        EntityEntry {
            rows,
            sha256: hex::encode(self.hasher.finalize()),
        }
    }
}

impl From<zip::result::ZipError> for StoreError {
    fn from(err: zip::result::ZipError) -> Self {
        Self::Internal(format!("zip: {err}"))
    }
}
