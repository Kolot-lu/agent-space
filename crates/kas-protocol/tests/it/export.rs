//! TypeScript export behaviour for the UI protocol.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_protocol::export_typescript;
use std::fs;
use std::path::{Path, PathBuf};

fn tmp_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("{name}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).expect("create tmp dir");
    dir
}

fn read_sorted_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("read_dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.is_file())
        .collect();
    entries.sort();
    entries
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .expect("file name")
                .to_string_lossy()
                .into_owned();
            let bytes = fs::read(&path).expect("read file");
            (name, bytes)
        })
        .collect()
}

#[test]
fn exports_index_and_root_types() {
    let dir = tmp_dir("kas-protocol-export-root");
    export_typescript(&dir).expect("export");
    assert!(dir.join("index.ts").is_file());
    assert!(dir.join("ClientMessage.ts").is_file());
    assert!(dir.join("ServerMessage.ts").is_file());
    let index = fs::read_to_string(dir.join("index.ts")).expect("index");
    assert!(index.contains("export * from \"./ClientMessage\";"));
    assert!(index.contains("export * from \"./ServerMessage\";"));
    assert!(index.contains("export * from \"./AgentStatus\";"));
    assert!(index.contains("export * from \"./UnixMillis\";"));
}

#[test]
fn no_bigint_in_bindings() {
    let dir = tmp_dir("kas-protocol-export-nobigint");
    export_typescript(&dir).expect("export");
    for entry in fs::read_dir(&dir).expect("read_dir") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("ts") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("read");
        assert!(
            !text.contains("bigint"),
            "{} contains bigint",
            path.display()
        );
    }
}

#[test]
fn export_is_deterministic() {
    let a = tmp_dir("kas-protocol-export-a");
    let b = tmp_dir("kas-protocol-export-b");
    export_typescript(&a).expect("export a");
    export_typescript(&b).expect("export b");
    assert_eq!(read_sorted_files(&a), read_sorted_files(&b));
}
