//! Maps query capture kinds onto [`kas_domain::SymbolKind`].

use kas_domain::{Language, SymbolKind};
use tree_sitter::Node;

/// Capture suffix after `definition.` to a [`SymbolKind`].
#[must_use]
pub(crate) fn kind_from_capture(capture: &str) -> SymbolKind {
    match capture {
        "module" => SymbolKind::Module,
        "struct" => SymbolKind::Struct,
        "enum" => SymbolKind::Enum,
        "trait" => SymbolKind::Trait,
        "interface" => SymbolKind::Interface,
        "class" => SymbolKind::Class,
        "type" => SymbolKind::TypeAlias,
        "function" => SymbolKind::Function,
        "method" => SymbolKind::Method,
        "const" | "static" => SymbolKind::Const,
        "component" => SymbolKind::Component,
        _ => SymbolKind::Other,
    }
}

/// Reclassifies a function as a method or UI component when the tree says so.
#[must_use]
pub(crate) fn refine_kind(
    language: Language,
    path: &str,
    node: Node<'_>,
    name: &str,
    kind: SymbolKind,
) -> SymbolKind {
    let kind = if kind == SymbolKind::Function && is_method_context(language, node) {
        SymbolKind::Method
    } else {
        kind
    };
    if is_component(language, path, node, name, kind) {
        SymbolKind::Component
    } else {
        kind
    }
}

fn is_method_context(language: Language, node: Node<'_>) -> bool {
    let mut current = node.parent();
    while let Some(parent) = current {
        if is_method_parent(language, parent.kind()) {
            return true;
        }
        current = parent.parent();
    }
    false
}

fn is_method_parent(language: Language, kind: &str) -> bool {
    match language {
        Language::Rust => matches!(kind, "impl_item" | "trait_item"),
        Language::TypeScript | Language::Tsx | Language::JavaScript => {
            matches!(
                kind,
                "class_declaration" | "class" | "abstract_class_declaration"
            )
        }
        Language::Python => kind == "class_definition",
    }
}

fn is_component(
    language: Language,
    path: &str,
    node: Node<'_>,
    name: &str,
    kind: SymbolKind,
) -> bool {
    if !matches!(
        kind,
        SymbolKind::Function | SymbolKind::Const | SymbolKind::Method
    ) {
        return false;
    }
    if !jsx_language(language, path) {
        return false;
    }
    if !name.chars().next().is_some_and(char::is_uppercase) {
        return false;
    }
    contains_jsx(node)
}

fn jsx_language(language: Language, path: &str) -> bool {
    language == Language::Tsx
        || path
            .rsplit('.')
            .next()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jsx"))
}

fn contains_jsx(node: Node<'_>) -> bool {
    let mut stack = vec![node];
    while let Some(current) = stack.pop() {
        if matches!(
            current.kind(),
            "jsx_element" | "jsx_self_closing_element" | "jsx_fragment"
        ) {
            return true;
        }
        let mut cursor = current.walk();
        for child in current.children(&mut cursor) {
            stack.push(child);
        }
    }
    false
}
