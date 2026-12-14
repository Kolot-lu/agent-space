//! Behaviour suite for [`FolderScanner`].

use crate::AppError;
use crate::ports::FolderScanner;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

/// Runs shared [`FolderScanner`] checks (validation) against `scanner`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(scanner: &dyn FolderScanner) {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let base = std::env::temp_dir().join(format!("kas-folder-scan-suite-{stamp}"));
    let _ = fs::remove_dir_all(&base);
    assert!(fs::create_dir_all(&base).is_ok());

    let missing = base.join("missing");
    let missing_err = scanner.scan(&missing).await;
    assert!(
        matches!(missing_err, Err(AppError::Validation(_))),
        "missing path must be Validation, got {missing_err:?}"
    );

    let file_path = base.join("not-a-dir");
    assert!(fs::write(&file_path, b"x").is_ok());
    let file_err = scanner.scan(&file_path).await;
    assert!(
        matches!(file_err, Err(AppError::Validation(_))),
        "file path must be Validation, got {file_err:?}"
    );

    let _ = fs::remove_dir_all(&base);
}
