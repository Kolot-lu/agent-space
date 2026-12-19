//! Snapshot tests for fixture mini-repos.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::CodeIndexer;
use kas_domain::{BlobHash, FileIndex, SymbolKind};
use kas_index::TreeSitterIndexer;
use std::fs;
use std::path::{Path, PathBuf};

fn blob() -> BlobHash {
    BlobHash::new("cccccccccccccccccccccccccccccccccccccccc").expect("blob")
}

fn fixtures(lang: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(lang)
}

fn collect_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    files
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read_dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            walk(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn index_fixture(lang: &str) -> (TreeSitterIndexer, Vec<FileIndex>) {
    let indexer = TreeSitterIndexer::new().expect("indexer");
    let root = fixtures(lang);
    let mut parsed = Vec::new();
    for path in collect_files(&root) {
        let rel = path
            .strip_prefix(&root)
            .expect("prefix")
            .to_string_lossy()
            .replace('\\', "/");
        let source = fs::read_to_string(&path).expect("read");
        if let Some(file) = indexer
            .index_file(&rel, &source, blob())
            .expect("index_file")
        {
            parsed.push(file);
        }
    }
    (indexer, parsed)
}

fn kind_label(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Module => "module",
        SymbolKind::Struct => "struct",
        SymbolKind::Enum => "enum",
        SymbolKind::Trait => "trait",
        SymbolKind::Interface => "interface",
        SymbolKind::Class => "class",
        SymbolKind::TypeAlias => "type_alias",
        SymbolKind::Function => "function",
        SymbolKind::Method => "method",
        SymbolKind::Const => "const",
        SymbolKind::Component => "component",
        SymbolKind::Other => "other",
    }
}

fn render_map(indexer: &TreeSitterIndexer, files: &[FileIndex]) -> String {
    let ranks = indexer.rank(files);
    let mut lines = Vec::new();
    for (path, qualified, rank) in ranks {
        let symbol = files
            .iter()
            .find(|file| file.path == path)
            .and_then(|file| {
                file.symbols
                    .iter()
                    .find(|symbol| symbol.qualified == qualified)
            })
            .expect("symbol");
        lines.push(format!(
            "{rank:.4} {path}:{} {} {qualified} — {}",
            symbol.line_start,
            kind_label(symbol.kind),
            symbol.signature
        ));
    }
    lines.join("\n")
}

fn snapshot_lang(lang: &str) {
    let (indexer, files) = index_fixture(lang);
    insta::assert_snapshot!(lang, render_map(&indexer, &files));
}

#[test]
fn rust_code_map() {
    snapshot_lang("rust");
}

#[test]
fn ts_code_map() {
    snapshot_lang("ts");
}

#[test]
fn tsx_code_map() {
    snapshot_lang("tsx");
}

#[test]
fn js_code_map() {
    snapshot_lang("js");
}

#[test]
fn python_code_map() {
    snapshot_lang("python");
}
