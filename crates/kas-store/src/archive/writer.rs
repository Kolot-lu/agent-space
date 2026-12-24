//! [`ArchiveWriter`]: streams projects from SQLite into a zip file.

use super::entities::{project_row, specs_for, stream_rows, stream_vectors};
use super::manifest;
use super::scrub::Scrub;
use super::zipout::{Entry, entry_options, write_blobs, write_skills};
use crate::db::Db;
use crate::error::StoreError;
use kas_app::{
    ARCHIVE_FORMAT, ARCHIVE_FORMAT_VERSION, AppResult, ArchiveManifest, ArchivePlan,
    ArchiveProject, ArchiveSink, CancelFlag, ExportProgress, MANIFEST_FILE, ManifestProject,
    ProgressFn,
};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Seek, Write};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use zip::ZipWriter;

const PROGRESS_EVERY: u64 = 200;
const VECTORS_FILE: &str = "index/vectors.jsonl";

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
        self.write_cancellable(plan, progress, &CancelFlag::default())
            .await
    }

    /// A cancel requested before this returns yields `Cancelled`, even when the
    /// blocking writer finished before it observed the flag.
    async fn write_cancellable(
        &self,
        plan: &ArchivePlan,
        progress: ProgressFn<'_>,
        cancel: &CancelFlag,
    ) -> AppResult<ArchiveManifest> {
        let (tx, mut rx) = unbounded_channel();
        let (db, plan, flag) = (self.db.clone(), plan.clone(), cancel.clone());
        let mut task = tokio::task::spawn_blocking(move || run(&db, &plan, &tx, &flag));
        let result = loop {
            tokio::select! {
                Some(event) = rx.recv() => progress(event),
                done = &mut task => break done,
            }
        };
        while let Ok(event) = rx.try_recv() {
            progress(event);
        }
        if cancel.is_cancelled() && matches!(&result, Ok(Ok(_))) {
            return Err(StoreError::Cancelled.into());
        }
        result.map_err(StoreError::from)?.map_err(Into::into)
    }
}

fn run(
    db: &Db,
    plan: &ArchivePlan,
    tx: &UnboundedSender<ExportProgress>,
    cancel: &CancelFlag,
) -> Result<ArchiveManifest, StoreError> {
    let file = File::create(&plan.path)?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let mut projects = Vec::with_capacity(plan.projects.len());
    for project in &plan.projects {
        projects.push(write_project(db, &mut zip, plan, project, (tx, cancel))?);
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
    (tx, cancel): (&UnboundedSender<ExportProgress>, &CancelFlag),
) -> Result<ManifestProject, StoreError> {
    let stop = || check(cancel);
    stop()?;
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
        stop()?;
        let rows = stream_rows(&conn, spec, &id, &mut |mut data| {
            stop()?;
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
    if plan.options.include_index {
        let mut entry = Entry::begin(zip, &format!("{dir}{VECTORS_FILE}"))?;
        let conn = db.lock()?;
        let rows = stream_vectors(&conn, &id, &mut |data| {
            stop()?;
            entry.line(&data)
        })?;
        drop(conn);
        entities.insert(VECTORS_FILE.to_owned(), entry.finish(rows));
        progress(VECTORS_FILE, rows);
    }
    stop()?;
    if let Some(root) = &project.skills_root {
        write_skills(db, zip, &id, &dir, root, &mut entities)?;
    }
    stop()?;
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

fn check(cancel: &CancelFlag) -> Result<(), StoreError> {
    if cancel.is_cancelled() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}

fn secret_names(db: &Db, project: &str) -> Result<BTreeMap<String, String>, StoreError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare("SELECT id, name FROM secrets WHERE project_id = ?1")?;
    let rows = stmt.query_map([project], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

impl From<zip::result::ZipError> for StoreError {
    fn from(err: zip::result::ZipError) -> Self {
        Self::Internal(format!("zip: {err}"))
    }
}
