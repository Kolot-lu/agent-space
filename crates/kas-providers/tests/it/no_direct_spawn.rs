//! Guard: provider code never spawns or kills processes itself (the runtime does).

use std::path::{Path, PathBuf};

/// Process APIs that must not appear in library code (the fake agent in `src/bin/` is a fixture).
const FORBIDDEN: &[&str] = &[
    "std::process::Command",
    "std::process::Stdio",
    "std::process::{",
    "tokio::process",
];

/// Library sources under `root`, skipping the `bin/` fixtures.
fn library_sources(root: &Path) -> Vec<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    let mut sources = Vec::new();
    while let Some(dir) = pending.pop() {
        for path in std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
        {
            if path.is_dir() && path.file_name().is_none_or(|name| name != "bin") {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                sources.push(path);
            }
        }
    }
    sources
}

#[test]
fn library_code_has_no_direct_process_api() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut hits = Vec::new();
    for path in library_sources(&src) {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        hits.extend(
            FORBIDDEN
                .iter()
                .filter(|needle| text.contains(**needle))
                .map(|needle| format!("{}: {needle}", path.display())),
        );
    }
    assert!(
        hits.is_empty(),
        "spawn through ProcessSpawner instead: {hits:#?}"
    );
}

/// Every provider process is logged with its caller, so a burst of them can be traced.
#[test]
fn every_provider_start_is_logged() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let silent: Vec<_> = library_sources(&src)
        .into_iter()
        .filter(|path| !path.ends_with("process.rs") && !path.ends_with("cli.rs"))
        .filter(|path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let starts = [".spawn(spec)", ".output(spec", ".spawn(login_spec"];
            starts.iter().any(|call| text.contains(call)) && !text.contains("log_start(")
        })
        .collect();
    assert!(
        silent.is_empty(),
        "call log_start before starting: {silent:#?}"
    );
}
