//! Reads the `{"v": n, "data": …}` lines of an entity file and upgrades each row.

use kas_app::{AppError, AppResult};
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Turns a row of entity `file` written as schema version `v` into the current version.
pub type Upgrader = fn(&str, u32, Value) -> AppResult<Value>;

/// Calls `each` with the upgraded `data` of every line of `path`.
pub(super) fn for_each_row(
    path: &Path,
    file: &str,
    upgrade: Upgrader,
    mut each: impl FnMut(Value) -> AppResult<()>,
) -> AppResult<u64> {
    let reader = BufReader::new(
        File::open(path).map_err(|err| AppError::Runtime(format!("open {file}: {err}")))?,
    );
    let mut count = 0;
    for (index, line) in reader.lines().enumerate() {
        let line = line.map_err(|err| AppError::Runtime(format!("read {file}: {err}")))?;
        if line.trim().is_empty() {
            continue;
        }
        let bad = |what: &str| AppError::Validation(format!("{file} line {}: {what}", index + 1));
        let mut parsed: Value = serde_json::from_str(&line).map_err(|err| bad(&err.to_string()))?;
        let version = parsed
            .get("v")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| bad("missing version"))?;
        let data = parsed
            .get_mut("data")
            .map(Value::take)
            .ok_or_else(|| bad("missing data"))?;
        each(upgrade(file, version, data)?)?;
        count += 1;
    }
    Ok(count)
}
