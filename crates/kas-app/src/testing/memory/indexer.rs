//! Scripted [`CodeIndexer`](crate::ports::CodeIndexer).

use crate::AppResult;
use crate::ports::CodeIndexer;
use crate::testing::util::lock;
use kas_domain::{BlobHash, FileIndex, Language};
use std::collections::HashMap;
use std::sync::Mutex;

/// Returns a scripted [`FileIndex`] per path; rank shares are equal.
#[derive(Default)]
pub struct FakeCodeIndexer {
    files: Mutex<HashMap<String, FileIndex>>,
}

impl FakeCodeIndexer {
    /// Empty indexer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Scripts the index returned for `path`.
    pub fn insert(&self, file: FileIndex) {
        lock(&self.files).insert(file.path.clone(), file);
    }
}

impl CodeIndexer for FakeCodeIndexer {
    fn language_of(&self, path: &str) -> Option<Language> {
        if let Some(file) = lock(&self.files).get(path) {
            return Some(file.language);
        }
        language_from_ext(path)
    }

    fn index_file(
        &self,
        path: &str,
        _source: &str,
        blob: BlobHash,
    ) -> AppResult<Option<FileIndex>> {
        if self.language_of(path).is_none() {
            return Ok(None);
        }
        let files = lock(&self.files);
        if let Some(file) = files.get(path) {
            let mut cloned = file.clone();
            cloned.blob = blob;
            path.clone_into(&mut cloned.path);
            return Ok(Some(cloned));
        }
        let Some(language) = language_from_ext(path) else {
            return Ok(None);
        };
        Ok(Some(FileIndex {
            path: path.to_owned(),
            repo: None,
            blob,
            language,
            symbols: Vec::new(),
            references: Vec::new(),
        }))
    }

    fn rank(&self, files: &[FileIndex]) -> Vec<(String, String, f64)> {
        let mut keys: Vec<(String, String)> = files
            .iter()
            .flat_map(|file| {
                file.symbols
                    .iter()
                    .map(|symbol| (file.path.clone(), symbol.qualified.clone()))
            })
            .collect();
        let count = keys.len();
        if count == 0 {
            return Vec::new();
        }
        let share = 1.0 / f64::from(u32::try_from(count).unwrap_or(u32::MAX));
        keys.drain(..)
            .map(|(path, qualified)| (path, qualified, share))
            .collect()
    }
}

fn language_from_ext(path: &str) -> Option<Language> {
    let ext = std::path::Path::new(path).extension()?;
    if ext.eq_ignore_ascii_case("rs") {
        Some(Language::Rust)
    } else if ext.eq_ignore_ascii_case("tsx") {
        Some(Language::Tsx)
    } else if ext.eq_ignore_ascii_case("ts") {
        Some(Language::TypeScript)
    } else if ext.eq_ignore_ascii_case("js") {
        Some(Language::JavaScript)
    } else if ext.eq_ignore_ascii_case("py") {
        Some(Language::Python)
    } else {
        None
    }
}
