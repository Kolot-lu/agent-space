//! Per-entity format upgraders: `v(n) -> v(n+1)` steps applied in order.

use crate::{AppError, AppResult};
use serde_json::Value;

/// Schema version every entity file is written with by this build.
pub const ENTITY_VERSION: u32 = 1;

/// One step turning a row of version `from` into version `from + 1`.
pub struct UpgradeStep {
    /// Version the step reads.
    pub from: u32,
    /// The conversion.
    pub run: fn(Value) -> AppResult<Value>,
}

/// Steps for rows of entity `file`, ordered by `from`. v1 has none.
#[must_use]
pub fn steps_for(_file: &str) -> &'static [UpgradeStep] {
    &[]
}

/// Applies `steps` from version `from` up to `to`.
///
/// # Errors
/// [`AppError::Validation`] when `from > to` (written by a newer app) or a step is missing.
pub fn run_chain(steps: &[UpgradeStep], from: u32, to: u32, mut row: Value) -> AppResult<Value> {
    if from > to {
        return Err(AppError::Validation(format!(
            "row version {from} is newer than supported {to}"
        )));
    }
    for version in from..to {
        let step = steps
            .iter()
            .find(|step| step.from == version)
            .ok_or_else(|| AppError::Validation(format!("no upgrader from version {version}")))?;
        row = (step.run)(row)?;
    }
    Ok(row)
}

/// Upgrades a row of entity `file` to [`ENTITY_VERSION`].
///
/// # Errors
/// See [`run_chain`].
pub fn upgrade_row(file: &str, from: u32, row: Value) -> AppResult<Value> {
    run_chain(steps_for(file), from, ENTITY_VERSION, row)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::unnecessary_wraps)]

    use super::*;
    use serde_json::json;

    fn add_a(mut row: Value) -> AppResult<Value> {
        row["trail"] = json!(format!("{}a", row["trail"].as_str().unwrap_or("")));
        Ok(row)
    }

    fn add_b(mut row: Value) -> AppResult<Value> {
        row["trail"] = json!(format!("{}b", row["trail"].as_str().unwrap_or("")));
        Ok(row)
    }

    #[test]
    fn v1_is_identity() {
        let row = json!({"id": 1});
        assert_eq!(upgrade_row("tasks.jsonl", 1, row.clone()).unwrap(), row);
    }

    #[test]
    fn chain_runs_steps_in_version_order() {
        let steps = [
            UpgradeStep {
                from: 2,
                run: add_b,
            },
            UpgradeStep {
                from: 1,
                run: add_a,
            },
        ];
        let out = run_chain(&steps, 1, 3, json!({"trail": ""})).unwrap();
        assert_eq!(out["trail"], "ab");
        let out = run_chain(&steps, 2, 3, json!({"trail": ""})).unwrap();
        assert_eq!(out["trail"], "b");
    }

    #[test]
    fn newer_rows_and_missing_steps_are_refused() {
        assert!(run_chain(&[], 3, 2, json!({})).is_err());
        assert!(run_chain(&[], 1, 2, json!({})).is_err());
    }
}
