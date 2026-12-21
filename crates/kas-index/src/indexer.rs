//! [`CodeIndexer`] implementation backed by tree-sitter.

use crate::error::IndexError;
use crate::extract::extract;
use crate::lang::{LangSet, compile_all, language_of};
use crate::rank::rank_symbols;
use kas_app::AppResult;
use kas_app::ports::CodeIndexer;
use kas_domain::{BlobHash, FileIndex, Language};
use tree_sitter::Parser;

/// Files larger than this are skipped (`Ok(None)`).
const MAX_FILE_BYTES: usize = 1024 * 1024;

/// Tree-sitter symbol extractor and `PageRank` ranker.
pub struct TreeSitterIndexer {
    langs: LangSet,
}

impl TreeSitterIndexer {
    /// Compiles every supported grammar and query.
    ///
    /// # Errors
    /// Returns [`IndexError`] when a grammar fails to load or a query file is invalid.
    pub fn new() -> Result<Self, IndexError> {
        Ok(Self {
            langs: compile_all()?,
        })
    }
}

impl CodeIndexer for TreeSitterIndexer {
    fn language_of(&self, path: &str) -> Option<Language> {
        language_of(path)
    }

    fn index_file(&self, path: &str, source: &str, blob: BlobHash) -> AppResult<Option<FileIndex>> {
        let Some(language) = language_of(path) else {
            return Ok(None);
        };
        if source.len() > MAX_FILE_BYTES || source.as_bytes().contains(&0) {
            return Ok(None);
        }
        let compiled = self.langs.get(language);
        let mut parser = Parser::new();
        parser
            .set_language(&compiled.grammar)
            .map_err(|err| IndexError::Grammar {
                language: language_label(language),
                message: err.to_string(),
            })?;
        let Some(tree) = parser.parse(source, None) else {
            tracing::debug!(path, "tree-sitter returned no tree");
            return Ok(Some(empty_index(path, blob, language)));
        };
        let extracted = extract(language, path, source, &tree, compiled);
        Ok(Some(FileIndex {
            path: path.to_owned(),
            repo: None,
            blob,
            language,
            symbols: extracted.symbols,
            references: extracted.references,
        }))
    }

    fn rank(&self, files: &[FileIndex]) -> Vec<(String, String, f64)> {
        rank_symbols(files)
    }
}

fn empty_index(path: &str, blob: BlobHash, language: Language) -> FileIndex {
    FileIndex {
        path: path.to_owned(),
        repo: None,
        blob,
        language,
        symbols: Vec::new(),
        references: Vec::new(),
    }
}

fn language_label(language: Language) -> &'static str {
    match language {
        Language::Rust => "rust",
        Language::TypeScript => "typescript",
        Language::Tsx => "tsx",
        Language::JavaScript => "javascript",
        Language::Python => "python",
    }
}
