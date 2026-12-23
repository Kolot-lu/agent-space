//! `update-state.json`: the record of an update in flight, readable before the store opens.

use kas_app::{AppError, AppResult, RECORD_FORMAT, UpdateRecord, UpdateStateFile};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// File name under the data directory.
pub const STATE_FILE: &str = "update-state.json";

/// JSON file adapter with atomic (`.part` + rename) writes.
pub struct JsonStateFile {
    path: PathBuf,
}

impl JsonStateFile {
    /// The record file of `data_dir`.
    #[must_use]
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(STATE_FILE),
        }
    }
}

fn failed(context: &str, err: impl std::fmt::Display) -> AppError {
    AppError::Runtime(format!("{context}: {err}"))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| failed("update-state.json task", err))?
}

fn read(path: &Path) -> AppResult<Option<UpdateRecord>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(failed("read update-state.json", err)),
    };
    let record: UpdateRecord =
        serde_json::from_slice(&bytes).map_err(|err| failed("parse update-state.json", err))?;
    if record.format != RECORD_FORMAT {
        return Err(AppError::Runtime(format!(
            "update-state.json has format {}, this build reads {RECORD_FORMAT}",
            record.format
        )));
    }
    Ok(Some(record))
}

fn write(path: &Path, record: &UpdateRecord) -> AppResult<()> {
    let json =
        serde_json::to_vec_pretty(record).map_err(|err| failed("encode update-state.json", err))?;
    let mut part = path.to_path_buf().into_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let mut file =
        std::fs::File::create(&part).map_err(|err| failed("write update-state.json", err))?;
    file.write_all(&json)
        .and_then(|()| file.sync_all())
        .map_err(|err| failed("write update-state.json", err))?;
    std::fs::rename(&part, path).map_err(|err| failed("replace update-state.json", err))
}

#[async_trait::async_trait]
impl UpdateStateFile for JsonStateFile {
    async fn load(&self) -> AppResult<Option<UpdateRecord>> {
        let path = self.path.clone();
        blocking(move || read(&path)).await
    }

    async fn save(&self, record: &UpdateRecord) -> AppResult<()> {
        let (path, record) = (self.path.clone(), record.clone());
        blocking(move || write(&path, &record)).await
    }

    async fn clear(&self) -> AppResult<()> {
        let path = self.path.clone();
        blocking(move || match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(failed("remove update-state.json", err)),
        })
        .await
    }
}
