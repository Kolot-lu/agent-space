//! `devices.json`: the registry of paired devices, rewritten atomically.

use super::error::ConnectError;
use super::files::{DEVICES_FILE, write_private_atomic};
use kas_protocol::{DeviceRecord, UnixMillis};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
struct File {
    devices: Vec<DeviceRecord>,
}

/// All device records, in the order they were added.
pub(crate) struct DeviceStore {
    path: PathBuf,
    records: Vec<DeviceRecord>,
}

impl DeviceStore {
    /// Loads the file, treating a missing one as empty.
    pub(crate) fn load(dir: &std::path::Path) -> Result<Self, ConnectError> {
        let path = dir.join(DEVICES_FILE);
        let records = match std::fs::read(&path) {
            Ok(bytes) => {
                serde_json::from_slice::<File>(&bytes)
                    .map_err(|err| ConnectError::Store(err.to_string()))?
                    .devices
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(err) => return Err(ConnectError::io("read devices.json", err)),
        };
        Ok(Self { path, records })
    }

    pub(crate) fn all(&self) -> Vec<DeviceRecord> {
        self.records.clone()
    }

    pub(crate) fn get(&self, id: &str) -> Option<DeviceRecord> {
        self.records.iter().find(|record| record.id == id).cloned()
    }

    pub(crate) fn insert(&mut self, record: DeviceRecord) -> Result<(), ConnectError> {
        self.records.push(record);
        self.save()
    }

    pub(crate) fn remove(&mut self, id: &str) -> Result<Option<DeviceRecord>, ConnectError> {
        let Some(index) = self.records.iter().position(|record| record.id == id) else {
            return Ok(None);
        };
        let removed = self.records.remove(index);
        self.save()?;
        Ok(Some(removed))
    }

    pub(crate) fn touch(&mut self, id: &str, at: UnixMillis) -> Result<(), ConnectError> {
        self.update(id, |record| record.last_seen = Some(at))
            .map(|_| ())
    }

    /// Applies `change` to one record and saves; `None` when the id is unknown.
    pub(crate) fn update(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut DeviceRecord),
    ) -> Result<Option<DeviceRecord>, ConnectError> {
        let Some(record) = self.records.iter_mut().find(|record| record.id == id) else {
            return Ok(None);
        };
        change(record);
        let updated = record.clone();
        self.save()?;
        Ok(Some(updated))
    }

    fn save(&self) -> Result<(), ConnectError> {
        let bytes = serde_json::to_vec_pretty(&File {
            devices: self.records.clone(),
        })
        .map_err(|err| ConnectError::Store(err.to_string()))?;
        write_private_atomic(&self.path, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_protocol::{DevicePermission, Transport};

    fn record(id: &str) -> DeviceRecord {
        DeviceRecord {
            id: id.into(),
            name: "vps".into(),
            daemon_key: "a2V5".into(),
            transport: Transport::Direct {
                url: "ws://10.0.0.2:7420".into(),
            },
            permission: DevicePermission::Full,
            added_at: UnixMillis(1),
            last_seen: None,
        }
    }

    fn store_with_a() -> (tempfile::TempDir, DeviceStore) {
        let dir = tempfile::tempdir().expect("dir");
        let mut store = DeviceStore::load(dir.path()).expect("load");
        store.insert(record("a")).expect("insert");
        (dir, store)
    }

    #[test]
    fn records_survive_a_reload_and_the_file_is_private() {
        let (dir, mut store) = store_with_a();
        store
            .update("a", |record| record.name = "home".into())
            .expect("rename");
        let again = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(again.get("a").expect("record").name, "home");
        crate::connect::files::assert_private(&dir.path().join(DEVICES_FILE));
    }

    #[test]
    fn a_crash_before_the_rename_keeps_the_old_file() {
        let (dir, mut store) = store_with_a();
        // A torn write from a crashed run only ever reaches the temp file.
        std::fs::write(dir.path().join("devices.json.tmp"), b"{ torn").expect("temp");
        let again = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(again.all().len(), 1);
        store.insert(record("b")).expect("insert after crash");
        assert_eq!(
            DeviceStore::load(dir.path()).expect("reload").all().len(),
            2
        );
    }

    #[test]
    fn a_corrupt_file_is_an_error_not_an_empty_registry() {
        let dir = tempfile::tempdir().expect("dir");
        std::fs::write(dir.path().join(DEVICES_FILE), b"nope").expect("write");
        assert!(DeviceStore::load(dir.path()).is_err());
    }
}
