//! [`ArchiveRestorer`]: writes one project of an unpacked archive into the database.

mod files;
mod forge;
mod idmap;
mod lines;
mod project;
mod secrets;
mod values;
mod vectors;

use super::entities::{Bind, Load, Section, Spec, all_specs};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{ProjectDelete, delete_project_data};
use idmap::IdMap;
use kas_app::ports::{
    ArchiveImport, IdGen, ManifestProject, ProjectImportPlan, ProjectImported, WriteMode,
};
use kas_app::{AppError, AppResult};
use kas_domain::ProjectId;
pub use lines::Upgrader;
use lines::for_each_row;
use rusqlite::types::Value as Sql;
use rusqlite::{Transaction, params_from_iter};
use secrets::{read_secrets, restore_secrets};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use values::sql_value;

const PROJECT_FILE: &str = "project.json";
const SECRETS_FILE: &str = "secrets.jsonl";
const VECTORS_FILE: &str = "index/vectors.jsonl";

/// Writes archived projects into the shared store connection.
#[derive(Clone)]
pub struct ArchiveRestorer {
    db: Db,
    ids: Arc<dyn IdGen>,
    upgrade: Upgrader,
}

impl ArchiveRestorer {
    pub(crate) fn new(db: Db, ids: Arc<dyn IdGen>) -> Self {
        Self {
            db,
            ids,
            upgrade: kas_app::upgrade_row,
        }
    }

    /// Replaces the row upgrader chain (tests inject older schema versions this way).
    #[must_use]
    pub fn with_upgrader(mut self, upgrade: Upgrader) -> Self {
        self.upgrade = upgrade;
        self
    }
}

#[async_trait::async_trait]
impl ArchiveImport for ArchiveRestorer {
    async fn import_project(
        &self,
        dir: &Path,
        project: &ManifestProject,
        plan: &ProjectImportPlan,
    ) -> AppResult<ProjectImported> {
        let (restorer, dir) = (self.clone(), dir.to_path_buf());
        let (project, plan) = (project.clone(), plan.clone());
        tokio::task::spawn_blocking(move || restorer.run(&dir, &project, &plan))
            .await
            .map_err(|err| AppError::from(StoreError::from(err)))?
    }
}

/// Converts any store-level failure into the application error.
pub(super) fn st<E: Into<StoreError>>(err: E) -> AppError {
    AppError::from(err.into())
}

/// State of one project import.
struct Job<'a> {
    dir: &'a Path,
    entry: &'a ManifestProject,
    plan: &'a ProjectImportPlan,
    ids: &'a Arc<dyn IdGen>,
    upgrade: Upgrader,
    data_dir: Option<PathBuf>,
    target: String,
    map: Option<IdMap>,
    missing: BTreeSet<String>,
    warnings: Vec<String>,
    written: Vec<PathBuf>,
}

impl Job<'_> {
    fn merging(&self) -> bool {
        self.plan.mode == WriteMode::Merge
    }

    fn rewrite(&mut self, data: &mut Value) {
        if let Some(map) = self.map.as_mut() {
            map.rewrite(data);
        }
    }
}

impl ArchiveRestorer {
    fn run(
        &self,
        dir: &Path,
        entry: &ManifestProject,
        plan: &ProjectImportPlan,
    ) -> AppResult<ProjectImported> {
        let mut map = (plan.mode == WriteMode::Copy).then(|| IdMap::new(Arc::clone(&self.ids)));
        let target = map
            .as_mut()
            .map_or_else(|| entry.id.clone(), |map| map.id_for(&entry.id));
        let mut job = Job {
            dir,
            entry,
            plan,
            ids: &self.ids,
            upgrade: self.upgrade,
            data_dir: self.db.data_dir().map(Path::to_path_buf),
            target,
            map,
            missing: BTreeSet::new(),
            warnings: Vec::new(),
            written: Vec::new(),
        };
        let mut guard = self.db.lock().map_err(st)?;
        let result = job.in_transaction(&mut guard);
        if result.is_err() {
            job.remove_written();
        }
        result
    }
}

impl Job<'_> {
    fn in_transaction(&mut self, conn: &mut rusqlite::Connection) -> AppResult<ProjectImported> {
        let tx = conn.transaction().map_err(st)?;
        let kept_secrets = self.prepare_target(&tx)?;
        let head = self.read_head()?;
        let repos = self.write_head(&tx, &head)?;
        restore_secrets(&tx, &kept_secrets)?;
        let mut inserted = BTreeMap::new();
        let mut kept = BTreeMap::new();
        let mut new_secrets = BTreeSet::new();
        for spec in ordered_specs() {
            if !self.entry.entities.contains_key(spec.file) {
                continue;
            }
            if spec.section == Section::Index && self.plan.mode == WriteMode::Copy {
                self.warnings
                    .push("the code index is rebuilt for a copy".to_owned());
                continue;
            }
            let (total, added) = self.load_file(&tx, spec, &mut new_secrets)?;
            inserted.insert(spec.file.to_owned(), added);
            if total > added {
                kept.insert(spec.file.to_owned(), total - added);
            }
        }
        if self.entry.entities.contains_key(VECTORS_FILE) && self.plan.mode != WriteMode::Copy {
            let path = super::reader::entity_path(self.dir, self.entry, VECTORS_FILE)?;
            let rows = self.load_vectors(&tx, &path, VECTORS_FILE)?;
            inserted.insert(VECTORS_FILE.to_owned(), rows);
        }
        self.write_forge(&tx, &head)?;
        self.copy_attachments(&tx)?;
        if let Some(skills) = self.skills_dir(&tx)? {
            self.copy_skills(&skills)?;
        }
        tx.commit().map_err(st)?;
        let mut missing = std::mem::take(&mut self.missing);
        missing.extend(new_secrets);
        Ok(ProjectImported {
            project: self.target.parse::<ProjectId>().map_err(|err| {
                AppError::Validation(format!("project id {}: {err}", self.target))
            })?,
            inserted,
            kept,
            repos,
            secrets_missing: missing,
            warnings: std::mem::take(&mut self.warnings),
        })
    }

    /// Replace removes the local project first; its secrets stay (values are device-local).
    fn prepare_target(&mut self, tx: &Transaction<'_>) -> AppResult<Vec<Vec<Sql>>> {
        if self.plan.mode != WriteMode::Replace {
            return Ok(Vec::new());
        }
        let kept = read_secrets(tx, &self.target)?;
        delete_project_data(tx, &self.target, ProjectDelete::ArchiveReplace)?;
        Ok(kept)
    }

    fn read_head(&mut self) -> AppResult<Value> {
        let path = super::reader::entity_path(self.dir, self.entry, PROJECT_FILE)?;
        let mut head = None;
        for_each_row(&path, PROJECT_FILE, self.upgrade, |row| {
            head = Some(row);
            Ok(())
        })?;
        let mut head = head.ok_or_else(|| {
            AppError::Validation("the archive has no project.json row".to_owned())
        })?;
        self.rewrite(&mut head);
        Ok(head)
    }

    /// Loads every row of one entity file; returns `(rows read, rows inserted)`.
    fn load_file(
        &mut self,
        tx: &Transaction<'_>,
        spec: &Spec,
        new_secrets: &mut BTreeSet<String>,
    ) -> AppResult<(u64, u64)> {
        let path = super::reader::entity_path(self.dir, self.entry, spec.file)?;
        let skip_existing = self.merging() || spec.file == SECRETS_FILE;
        let mut added = 0;
        let upgrade = self.upgrade;
        let total = for_each_row(&path, spec.file, upgrade, |mut data| {
            self.rewrite(&mut data);
            if let Some(fresh) = spec.fresh {
                fresh(&mut data);
            }
            self.resolve_placeholders(tx, spec.file, &mut data)?;
            for (index, load) in spec.loads.iter().enumerate() {
                let changed = run_load(tx, load, &self.target, &data, skip_existing)?;
                if index == 0 {
                    added += changed;
                    if spec.file == SECRETS_FILE && changed > 0 {
                        note_secret(&data, new_secrets);
                    }
                }
            }
            Ok(())
        })?;
        Ok((total, added))
    }
}

fn note_secret(data: &Value, names: &mut BTreeSet<String>) {
    if let Some(name) = data.get("name").and_then(Value::as_str) {
        names.insert(name.to_owned());
    }
}

/// The secrets entity first (so placeholders can resolve), then the table order.
fn ordered_specs() -> impl Iterator<Item = &'static Spec> {
    all_specs()
        .filter(|spec| spec.file == SECRETS_FILE)
        .chain(all_specs().filter(|spec| spec.file != SECRETS_FILE))
}

fn run_load(
    tx: &Transaction<'_>,
    load: &Load,
    target: &str,
    data: &Value,
    skip_existing: bool,
) -> AppResult<u64> {
    let mut sql = load.sql.to_owned();
    if skip_existing {
        sql.push_str(" ON CONFLICT DO NOTHING");
    }
    let params: Vec<Sql> = match load.bind {
        Bind::Typed(derive) => derive(data).map_err(st)?,
        Bind::Keys(keys) => {
            let mut params = vec![Sql::Text(target.to_owned())];
            for key in keys {
                params.push(if key.is_empty() {
                    Sql::Text(serde_json::to_string(data).map_err(st)?)
                } else {
                    sql_value(data.get(*key).unwrap_or(&Value::Null)).map_err(st)?
                });
            }
            params
        }
    };
    let changed = tx.execute(&sql, params_from_iter(params)).map_err(st)?;
    Ok(u64::try_from(changed).unwrap_or(0))
}
