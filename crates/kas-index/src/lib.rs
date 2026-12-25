//! Code map: symbol extraction and reference ranking for project memory.
//!
//! Builds the code map: symbol extraction and reference-graph ranking used by project memory.
//! `Tree-sitter` grammars and ranking live here. Embedding models and search fusion belong
//! elsewhere; this crate does not talk to LLMs. Onboarding detectors live in [`detect`].

pub mod detect;
mod detector;
mod error;
mod extract;
mod indexer;
mod keywords;
mod kind;
mod lang;
mod qualify;
mod rank;
mod text;

pub use detect::{
    CommandFound, CommandKind, EnvFileFound, GitInfo, IconFormat, IconFound, McpConfigFound,
    PlanFileFound, RepoFindings, RuleFileFound, SkillFound, StackItem, StackKind, detect_repo,
};
pub use detector::IndexRepoDetector;
pub use error::IndexError;
pub use indexer::TreeSitterIndexer;

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::TreeSitterIndexer;
    use kas_app::ports::CodeIndexer;
    use kas_domain::{BlobHash, Language, SymbolKind};

    fn indexer() -> TreeSitterIndexer {
        TreeSitterIndexer::new().expect("grammars")
    }

    fn blob() -> BlobHash {
        BlobHash::new("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").expect("blob")
    }

    #[test]
    fn nul_and_oversize_are_skipped() {
        let indexer = indexer();
        let blob = blob();
        assert!(
            indexer
                .index_file("a.rs", "fn a() {}\0", blob.clone())
                .expect("index")
                .is_none()
        );
        let huge = "a".repeat(1024 * 1024 + 1);
        assert!(
            indexer
                .index_file("a.rs", &huge, blob)
                .expect("index")
                .is_none()
        );
    }

    #[test]
    fn syntax_error_still_yields_valid_definitions() {
        let indexer = indexer();
        let source = "fn good() {}\nfn broken( {\nfn also_good() {}\n";
        let file = indexer
            .index_file("src/lib.rs", source, blob())
            .expect("index")
            .expect("indexed");
        let names: Vec<_> = file
            .symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert!(names.contains(&"good"));
        assert!(names.contains(&"also_good"));
    }

    #[test]
    fn tsx_capitalised_fn_returning_jsx_is_component() {
        let indexer = indexer();
        let source = "export function Button() {\n  return <button>ok</button>;\n}\n";
        let file = indexer
            .index_file("src/Button.tsx", source, blob())
            .expect("index")
            .expect("indexed");
        let button = file
            .symbols
            .iter()
            .find(|symbol| symbol.name == "Button")
            .expect("Button");
        assert_eq!(button.kind, SymbolKind::Component);
        assert_eq!(indexer.language_of("src/Button.tsx"), Some(Language::Tsx));
    }

    #[test]
    fn extracts_rust_docs_and_collapses_signature() {
        let indexer = indexer();
        let source = "/// Opens the store.\n///\n/// More.\npub fn open_store() {\n}\n";
        let file = indexer
            .index_file("src/store.rs", source, blob())
            .expect("index")
            .expect("indexed");
        let symbol = file
            .symbols
            .iter()
            .find(|s| s.name == "open_store")
            .expect("fn");
        assert_eq!(symbol.doc.as_deref(), Some("Opens the store."));
        assert_eq!(symbol.signature, "pub fn open_store()");
        assert_eq!(symbol.qualified, "store::open_store");
    }
}
