//! `iroh.json` in the data dir: how `kas pair` learns the running daemon's iroh address.
//!
//! It holds only public values (the endpoint id and the relay URL), never a secret.

use kas_remote::IrohHints;
use serde::{Deserialize, Serialize};
use std::path::Path;

const FILE: &str = "iroh.json";

#[derive(Serialize, Deserialize)]
struct Info {
    endpoint_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<String>,
}

/// Records the running endpoint; failures are logged, `kas pair` then omits the hints.
pub(crate) fn write(dir: &Path, hints: &IrohHints) {
    let info = Info {
        endpoint_id: hints.endpoint_id.clone(),
        relay: hints.relay.clone(),
    };
    let result = serde_json::to_vec(&info)
        .map_err(std::io::Error::other)
        .and_then(|bytes| std::fs::write(dir.join(FILE), bytes));
    if let Err(err) = result {
        tracing::warn!(%err, "could not record the iroh address");
    }
}

/// Forgets an earlier run's address.
pub(crate) fn clear(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(FILE));
}

/// The recorded address, if the daemon in `dir` runs with iroh.
pub(crate) fn read(dir: &Path) -> Option<IrohHints> {
    let bytes = std::fs::read(dir.join(FILE)).ok()?;
    let info: Info = serde_json::from_slice(&bytes).ok()?;
    Some(IrohHints {
        endpoint_id: info.endpoint_id,
        relay: info.relay,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_hints_read_back_and_clear_removes_them() {
        let dir = tempfile::tempdir().expect("dir");
        assert!(read(dir.path()).is_none());
        let hints = IrohHints {
            endpoint_id: "abc".into(),
            relay: Some("https://relay.example.invalid/".into()),
        };
        write(dir.path(), &hints);
        assert_eq!(read(dir.path()), Some(hints));
        clear(dir.path());
        assert!(read(dir.path()).is_none());
    }
}
