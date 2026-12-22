//! Files that travel with a project: attachment blobs and skill folders.

use super::{Job, st};
use crate::archive::reader::entity_path;
use kas_app::{AppError, AppResult};
use rusqlite::Transaction;
use std::path::{Path, PathBuf};

impl Job<'_> {
    /// Copies `attachments/<sha256>` blobs of the archive next to the project's data.
    pub(super) fn copy_attachments(&mut self, tx: &Transaction<'_>) -> AppResult<()> {
        let Some(data_dir) = self.data_dir.clone() else {
            return Ok(());
        };
        let mut stmt = tx
            .prepare("SELECT DISTINCT sha256, name FROM attachments WHERE project_id = ?1")
            .map_err(st)?;
        let rows: Vec<(String, String)> = stmt
            .query_map([&self.target], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(st)?
            .collect::<Result<_, _>>()
            .map_err(st)?;
        for (sha, name) in rows {
            let key = format!("attachments/{sha}");
            if !self.entry.entities.contains_key(&key) {
                continue;
            }
            let dest = data_dir
                .join("projects")
                .join(&self.target)
                .join("attachments")
                .join(&sha)
                .join(plain_name(&name)?);
            self.copy_in(&key, &dest)?;
        }
        Ok(())
    }

    /// Copies `skills/<name>/…` into the project's skill library folder.
    pub(super) fn copy_skills(&mut self, root: &Path) -> AppResult<()> {
        let keys: Vec<String> = self
            .entry
            .entities
            .keys()
            .filter(|key| key.starts_with("skills/"))
            .cloned()
            .collect();
        for key in keys {
            let relative = key.trim_start_matches("skills/");
            let dest = root.join(relative);
            self.copy_in(&key, &dest)?;
        }
        Ok(())
    }

    /// Copies one archive file to `dest` unless a file is already there.
    fn copy_in(&mut self, key: &str, dest: &Path) -> AppResult<()> {
        if dest.exists() {
            self.warnings
                .push(format!("kept the existing file {}", dest.display()));
            return Ok(());
        }
        let from = entity_path(self.dir, self.entry, key)?;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|err| io_error(&err))?;
        }
        std::fs::copy(&from, dest).map_err(|err| io_error(&err))?;
        self.written.push(dest.to_path_buf());
        Ok(())
    }

    /// Removes the files this job created (after a failed transaction).
    pub(super) fn remove_written(&mut self) {
        for path in self.written.drain(..) {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Project folder holding the skill library, when the project has a root.
    pub(super) fn skills_dir(&self, tx: &Transaction<'_>) -> AppResult<Option<PathBuf>> {
        let root: String = tx
            .query_row(
                "SELECT root FROM projects WHERE id = ?1",
                [&self.target],
                |row| row.get(0),
            )
            .map_err(st)?;
        Ok((!root.is_empty()).then(|| kas_app::project_skills_root(Path::new(&root))))
    }
}

fn plain_name(name: &str) -> AppResult<&Path> {
    let path = Path::new(name);
    let ok = path.components().count() == 1 && path.file_name().is_some();
    if ok {
        Ok(path)
    } else {
        Err(AppError::Validation(format!(
            "attachment name `{name}` is not a plain file name"
        )))
    }
}

fn io_error(err: &std::io::Error) -> AppError {
    AppError::Runtime(format!("copy archive file: {err}"))
}
