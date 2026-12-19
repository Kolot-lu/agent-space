//! Language detection and compiled tree-sitter grammars.

use crate::error::IndexError;
use kas_domain::Language;
use tree_sitter::{Language as TsLanguage, Query};

/// Query sources, one file per grammar.
const RUST_QUERY: &str = include_str!("../queries/rust.scm");
const TYPESCRIPT_QUERY: &str = include_str!("../queries/typescript.scm");
const TSX_QUERY: &str = include_str!("../queries/tsx.scm");
const JAVASCRIPT_QUERY: &str = include_str!("../queries/javascript.scm");
const PYTHON_QUERY: &str = include_str!("../queries/python.scm");

/// Compiled grammar plus its definition/reference query.
pub(crate) struct CompiledLang {
    pub(crate) grammar: TsLanguage,
    pub(crate) query: Query,
    pub(crate) python: bool,
}

/// Language for `path` from its extension.
#[must_use]
pub(crate) fn language_of(path: &str) -> Option<Language> {
    let ext = std::path::Path::new(path).extension()?.to_str()?;
    if ext.eq_ignore_ascii_case("rs") {
        Some(Language::Rust)
    } else if ext.eq_ignore_ascii_case("tsx") {
        Some(Language::Tsx)
    } else if eq_any(ext, &["ts", "mts", "cts"]) {
        Some(Language::TypeScript)
    } else if eq_any(ext, &["js", "mjs", "cjs", "jsx"]) {
        Some(Language::JavaScript)
    } else if ext.eq_ignore_ascii_case("py") {
        Some(Language::Python)
    } else {
        None
    }
}

fn eq_any(ext: &str, options: &[&str]) -> bool {
    options
        .iter()
        .any(|option| ext.eq_ignore_ascii_case(option))
}

/// Compiles every supported grammar.
pub(crate) fn compile_all() -> Result<LangSet, IndexError> {
    Ok(LangSet {
        rust: compile("rust", tree_sitter_rust::LANGUAGE.into(), RUST_QUERY, false)?,
        typescript: compile(
            "typescript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            TYPESCRIPT_QUERY,
            false,
        )?,
        tsx: compile(
            "tsx",
            tree_sitter_typescript::LANGUAGE_TSX.into(),
            TSX_QUERY,
            false,
        )?,
        javascript: compile(
            "javascript",
            tree_sitter_javascript::LANGUAGE.into(),
            JAVASCRIPT_QUERY,
            false,
        )?,
        python: compile(
            "python",
            tree_sitter_python::LANGUAGE.into(),
            PYTHON_QUERY,
            true,
        )?,
    })
}

fn compile(
    label: &'static str,
    grammar: TsLanguage,
    query_src: &str,
    python: bool,
) -> Result<CompiledLang, IndexError> {
    let query = Query::new(&grammar, query_src).map_err(|err| IndexError::Query {
        language: label,
        message: err.to_string(),
    })?;
    Ok(CompiledLang {
        grammar,
        query,
        python,
    })
}

/// All compiled languages.
pub(crate) struct LangSet {
    rust: CompiledLang,
    typescript: CompiledLang,
    tsx: CompiledLang,
    javascript: CompiledLang,
    python: CompiledLang,
}

impl LangSet {
    pub(crate) fn get(&self, language: Language) -> &CompiledLang {
        match language {
            Language::Rust => &self.rust,
            Language::TypeScript => &self.typescript,
            Language::Tsx => &self.tsx,
            Language::JavaScript => &self.javascript,
            Language::Python => &self.python,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::language_of;
    use kas_domain::Language;

    #[test]
    fn extension_table() {
        assert_eq!(language_of("a.rs"), Some(Language::Rust));
        assert_eq!(language_of("a.ts"), Some(Language::TypeScript));
        assert_eq!(language_of("a.mts"), Some(Language::TypeScript));
        assert_eq!(language_of("a.cts"), Some(Language::TypeScript));
        assert_eq!(language_of("a.tsx"), Some(Language::Tsx));
        assert_eq!(language_of("a.js"), Some(Language::JavaScript));
        assert_eq!(language_of("a.mjs"), Some(Language::JavaScript));
        assert_eq!(language_of("a.cjs"), Some(Language::JavaScript));
        assert_eq!(language_of("a.jsx"), Some(Language::JavaScript));
        assert_eq!(language_of("a.py"), Some(Language::Python));
        assert_eq!(language_of("a.md"), None);
        assert_eq!(language_of("Makefile"), None);
    }
}
