//! The open forwards of every device, and the events that say they changed.

use super::tunnel::{ForwardAuth, ForwardRequest, ForwardTransport, OpenedForward};
use crate::connect::status::StatusBoard;
use kas_protocol::{ApiError, ControlEvent, ErrorCode, ForwardRecord, ForwardState};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

struct Entry {
    record: ForwardRecord,
    _forward: OpenedForward,
}

/// Open forwards keyed by device and local port.
pub(crate) struct Forwards {
    entries: Mutex<BTreeMap<(String, u16), Entry>>,
    board: Arc<StatusBoard>,
    avoid: Vec<u16>,
}

impl Forwards {
    /// `avoid` lists the local ports no forward may take (the daemon and sidecar ports).
    pub(crate) fn new(board: Arc<StatusBoard>, avoid: Vec<u16>) -> Self {
        Self {
            entries: Mutex::new(BTreeMap::new()),
            board,
            avoid,
        }
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, BTreeMap<(String, u16), Entry>> {
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Opens a forward of `port` on `device`, or returns the one already open for it.
    ///
    /// # Errors
    /// The failure of the transport, or a bad request.
    pub(crate) async fn open(
        &self,
        device: &str,
        transport: &dyn ForwardTransport,
        auth: ForwardAuth,
        port: u16,
        local_port: Option<u16>,
    ) -> Result<ForwardRecord, ApiError> {
        if port == 0 {
            return Err(ApiError {
                code: ErrorCode::BadRequest,
                message: "the port must be 1 to 65535".into(),
            });
        }
        if let Some(existing) = self.existing(device, port, local_port) {
            return Ok(existing);
        }
        let request = ForwardRequest {
            port,
            local_port,
            avoid: self.avoid.clone(),
            auth,
        };
        let forward = transport.open(request).await.map_err(|err| err.api())?;
        let record = ForwardRecord {
            device: device.to_owned(),
            remote_port: port,
            local_port: forward.local_port,
            state: ForwardState::Open,
            error: None,
        };
        self.entries().insert(
            (device.to_owned(), forward.local_port),
            Entry {
                record: record.clone(),
                _forward: forward,
            },
        );
        self.changed(device);
        Ok(record)
    }

    fn existing(&self, device: &str, port: u16, local_port: Option<u16>) -> Option<ForwardRecord> {
        let entries = self.entries();
        entries
            .values()
            .map(|entry| &entry.record)
            .find(|record| {
                record.device == device
                    && record.remote_port == port
                    && local_port.is_none_or(|wanted| wanted == record.local_port)
            })
            .cloned()
    }

    /// Closes one forward and returns its record, marked closed.
    ///
    /// # Errors
    /// `NotFound` when no such forward is open.
    pub(crate) fn close(&self, device: &str, local_port: u16) -> Result<ForwardRecord, ApiError> {
        let removed = self.entries().remove(&(device.to_owned(), local_port));
        let Some(entry) = removed else {
            return Err(ApiError {
                code: ErrorCode::NotFound,
                message: "no such forward".into(),
            });
        };
        self.changed(device);
        Ok(ForwardRecord {
            state: ForwardState::Closed,
            ..entry.record
        })
    }

    /// Open forwards, of one device or of all.
    pub(crate) fn list(&self, device: Option<&str>) -> Vec<ForwardRecord> {
        let entries = self.entries();
        entries
            .values()
            .map(|entry| &entry.record)
            .filter(|record| device.is_none_or(|wanted| wanted == record.device))
            .cloned()
            .collect()
    }

    /// Closes every forward of `device`.
    pub(crate) fn close_device(&self, device: &str) {
        let closed = {
            let mut entries = self.entries();
            let before = entries.len();
            entries.retain(|(owner, _), _| owner != device);
            before != entries.len()
        };
        if closed {
            self.changed(device);
        }
    }

    /// Closes every forward.
    pub(crate) fn close_all(&self) {
        let devices: BTreeSet<String> = {
            let mut entries = self.entries();
            let owners = entries.keys().map(|(device, _)| device.clone()).collect();
            entries.clear();
            owners
        };
        for device in devices {
            self.changed(&device);
        }
    }

    fn changed(&self, device: &str) {
        self.board.publish(ControlEvent::ForwardsChanged {
            device: device.to_owned(),
        });
    }
}
