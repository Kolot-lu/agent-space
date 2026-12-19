#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{load_semantic_search, save_semantic_search};

#[test]
fn missing_file_means_off() {
    let dir = tempfile::tempdir().expect("temp");
    assert!(!load_semantic_search(dir.path()));
}

#[test]
fn save_then_load_round_trips() {
    let dir = tempfile::tempdir().expect("temp");
    save_semantic_search(dir.path(), true).expect("save on");
    assert!(load_semantic_search(dir.path()));
    save_semantic_search(dir.path(), false).expect("save off");
    assert!(!load_semantic_search(dir.path()));
}

#[test]
fn corrupt_file_means_off() {
    let dir = tempfile::tempdir().expect("temp");
    let memory = dir.path().join("memory");
    std::fs::create_dir_all(&memory).expect("dir");
    std::fs::write(memory.join("settings.json"), b"{not json").expect("write");
    assert!(!load_semantic_search(dir.path()));
}
