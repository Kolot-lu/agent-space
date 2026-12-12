//! Generate and check TypeScript bindings from `as-protocol`.

use crate::run::Error;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Workspace root (`xtask/Cargo.toml` parent).
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Checked-in generated bindings directory.
fn generated_dir() -> PathBuf {
    workspace_root().join("app/src/generated")
}

/// Temporary directory used by `--check`.
fn check_dir() -> PathBuf {
    workspace_root().join("target/gen-ts-check")
}

fn fail(message: impl Into<String>) -> Error {
    Error::InProcess {
        step: "gen-ts".to_owned(),
        message: message.into(),
    }
}

fn export_fresh(dir: &Path) -> Result<(), Error> {
    if dir.exists() {
        fs::remove_dir_all(dir)
            .map_err(|source| fail(format!("failed to remove {}: {source}", dir.display())))?;
    }
    as_protocol::export_typescript(dir).map_err(|err| fail(err.to_string()))
}

/// Delete `app/src/generated/` and regenerate TypeScript bindings into it.
pub(crate) fn generate() -> Result<(), Error> {
    export_fresh(&generated_dir())
}

/// Export into `target/gen-ts-check/` and compare with `app/src/generated/`.
pub(crate) fn check() -> Result<(), Error> {
    let expected = generated_dir();
    let actual = check_dir();
    export_fresh(&actual)?;
    compare_dirs(&expected, &actual).map_err(fail)
}

/// Compare two binding directories by file name and bytes.
///
/// Error messages list bare file names (not workspace-relative paths).
pub(crate) fn compare_dirs(expected_dir: &Path, actual_dir: &Path) -> Result<(), String> {
    let expected = read_tree(expected_dir)?;
    let actual = read_tree(actual_dir)?;
    let expected_names: BTreeSet<_> = expected.keys().cloned().collect();
    let actual_names: BTreeSet<_> = actual.keys().cloned().collect();
    let missing: Vec<_> = expected_names.difference(&actual_names).cloned().collect();
    let extra: Vec<_> = actual_names.difference(&expected_names).cloned().collect();
    let mut changed = Vec::new();
    for name in expected_names.intersection(&actual_names) {
        if expected.get(name) != actual.get(name) {
            changed.push(name.clone());
        }
    }
    if missing.is_empty() && extra.is_empty() && changed.is_empty() {
        return Ok(());
    }
    let mut parts = Vec::new();
    if !missing.is_empty() {
        parts.push(format!("missing: {}", missing.join(", ")));
    }
    if !extra.is_empty() {
        parts.push(format!("extra: {}", extra.join(", ")));
    }
    if !changed.is_empty() {
        parts.push(format!("changed: {}", changed.join(", ")));
    }
    parts.push("run `cargo xtask gen-ts`".to_owned());
    Err(parts.join("; "))
}

fn read_tree(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    if !dir.is_dir() {
        return Err(format!("directory missing: {}", dir.display()));
    }
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("read {}: {e}", dir.display()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("non-utf8 file name in {}", dir.display()))?
            .to_owned();
        let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        files.insert(name, bytes);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::compare_dirs;
    use std::fs;
    use std::path::PathBuf;

    fn temp_pair(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join("agent-space-xtask").join(name);
        let _ = fs::remove_dir_all(&base);
        let a = base.join("a");
        let b = base.join("b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        (a, b)
    }

    #[test]
    fn compare_dirs_ok_when_identical() {
        let (a, b) = temp_pair("gen-ts-compare-ok");
        fs::write(a.join("index.ts"), b"same\n").unwrap();
        fs::write(b.join("index.ts"), b"same\n").unwrap();
        assert!(compare_dirs(&a, &b).is_ok());
    }

    #[test]
    fn compare_dirs_reports_missing_extra_changed() {
        let (expected, actual) = temp_pair("gen-ts-compare-diff");
        fs::write(expected.join("only_exp.ts"), b"e\n").unwrap();
        fs::write(expected.join("shared.ts"), b"old\n").unwrap();
        fs::write(actual.join("only_act.ts"), b"a\n").unwrap();
        fs::write(actual.join("shared.ts"), b"new\n").unwrap();
        let err = compare_dirs(&expected, &actual).unwrap_err();
        assert!(err.contains("missing: only_exp.ts"), "{err}");
        assert!(err.contains("extra: only_act.ts"), "{err}");
        assert!(err.contains("changed: shared.ts"), "{err}");
        assert!(err.contains("run `cargo xtask gen-ts`"), "{err}");
    }
}
