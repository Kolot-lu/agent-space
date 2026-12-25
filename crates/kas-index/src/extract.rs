//! Runs a language query and builds symbols plus referenced identifiers.

use crate::keywords::is_keyword;
use crate::kind::{kind_from_capture, refine_kind};
use crate::lang::CompiledLang;
use crate::qualify::qualify;
use crate::text::{body_of, doc_of, node_text, signature_of};
use kas_domain::{Language, Symbol};
use std::collections::{BTreeSet, HashMap};
use tree_sitter::{Node, QueryCursor, QueryMatch, StreamingIterator, Tree};

/// Definitions and references extracted from one parse tree.
pub(crate) struct Extracted {
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) references: Vec<String>,
}

struct MatchSink<'a> {
    symbols: &'a mut Vec<Symbol>,
    seen: &'a mut BTreeSet<(usize, String)>,
    references: &'a mut BTreeSet<String>,
}

/// Extracts symbols and references from `tree`.
pub(crate) fn extract(
    language: Language,
    path: &str,
    source: &str,
    tree: &Tree,
    compiled: &CompiledLang,
) -> Extracted {
    let mut cursor = QueryCursor::new();
    let names = compiled.query.capture_names();
    let mut symbols = Vec::new();
    let mut seen = BTreeSet::new();
    let mut references = BTreeSet::new();
    let mut matches = cursor.matches(&compiled.query, tree.root_node(), source.as_bytes());
    while let Some(matched) = matches.next() {
        collect_match(
            language,
            path,
            source,
            compiled,
            names,
            matched,
            &mut MatchSink {
                symbols: &mut symbols,
                seen: &mut seen,
                references: &mut references,
            },
        );
    }
    let defined: BTreeSet<String> = symbols.iter().map(|symbol| symbol.name.clone()).collect();
    references.retain(|name| !defined.contains(name) && !is_keyword(language, name));
    symbols.sort_by(|left, right| {
        left.line_start
            .cmp(&right.line_start)
            .then_with(|| left.qualified.cmp(&right.qualified))
    });
    number_duplicates(&mut symbols);
    Extracted {
        symbols,
        references: references.into_iter().collect(),
    }
}

/// Keeps qualified names unique within a file: later repeats (overloads, accessor pairs,
/// `cfg` twins, redefinitions) become `name#2`, `name#3`, … in source order.
fn number_duplicates(symbols: &mut [Symbol]) {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut repeats: HashMap<String, u32> = HashMap::new();
    for symbol in symbols.iter_mut() {
        if taken.insert(symbol.qualified.clone()) {
            continue;
        }
        let base = symbol.qualified.clone();
        let counter = repeats.entry(base.clone()).or_insert(1);
        loop {
            *counter = counter.saturating_add(1);
            let candidate = format!("{base}#{counter}");
            if taken.insert(candidate.clone()) {
                symbol.qualified = candidate;
                break;
            }
        }
    }
}

fn collect_match(
    language: Language,
    path: &str,
    source: &str,
    compiled: &CompiledLang,
    capture_names: &[&str],
    matched: &QueryMatch<'_, '_>,
    sink: &mut MatchSink<'_>,
) {
    let mut definition: Option<(Node<'_>, &str)> = None;
    let mut name_node: Option<Node<'_>> = None;
    for capture in matched.captures() {
        let cap_name = capture_names
            .get(capture.index as usize)
            .copied()
            .unwrap_or("");
        if let Some(kind) = cap_name.strip_prefix("definition.") {
            definition = Some((capture.node, kind));
        } else if cap_name == "name" {
            name_node = Some(capture.node);
        } else if cap_name == "reference" {
            let text = node_text(source, capture.node);
            if !text.is_empty() {
                sink.references.insert(text.to_owned());
            }
        }
    }
    let (Some((node, kind_name)), Some(name_node)) = (definition, name_node) else {
        return;
    };
    let name = node_text(source, name_node).to_owned();
    if name.is_empty() || !sink.seen.insert((node.start_byte(), name.clone())) {
        return;
    }
    sink.symbols.push(build_symbol(
        language,
        path,
        source,
        compiled.python,
        expand_definition(node),
        &name,
        kind_name,
    ));
}

fn expand_definition(node: Node<'_>) -> Node<'_> {
    let mut current = node;
    while let Some(parent) = current.parent() {
        if matches!(
            parent.kind(),
            "export_statement" | "lexical_declaration" | "variable_declaration"
        ) {
            current = parent;
        } else {
            break;
        }
    }
    current
}

fn build_symbol(
    language: Language,
    path: &str,
    source: &str,
    python: bool,
    node: Node<'_>,
    name: &str,
    kind_name: &str,
) -> Symbol {
    let kind = refine_kind(language, path, node, name, kind_from_capture(kind_name));
    let start = node.start_position();
    let end = node.end_position();
    Symbol {
        name: name.to_owned(),
        qualified: qualify(language, path, source, node, name),
        kind,
        path: path.to_owned(),
        repo: None,
        line_start: u32::try_from(start.row.saturating_add(1)).unwrap_or(u32::MAX),
        line_end: u32::try_from(end.row.saturating_add(1)).unwrap_or(u32::MAX),
        signature: signature_of(source, node, python),
        doc: doc_of(source, node, python),
        body: body_of(source, node),
        rank: 0.0,
    }
}
