//! Qualified names and Rust module paths derived from file paths.

use kas_domain::Language;
use tree_sitter::Node;

use crate::text::node_text;

/// Module path encoded by a Rust source file (`src/a/b.rs` → `a::b`).
#[must_use]
pub(crate) fn rust_module_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut parts: Vec<&str> = normalized
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let Some(file) = parts.pop() else {
        return String::new();
    };
    if let Some(index) = parts.iter().rposition(|part| *part == "src") {
        parts.drain(..=index);
    }
    match file {
        "lib.rs" | "main.rs" | "mod.rs" => {}
        other => {
            if let Some(stem) = other.strip_suffix(".rs") {
                parts.push(stem);
            }
        }
    }
    parts.join("::")
}

/// Joins enclosing names with the language separator.
#[must_use]
pub(crate) fn qualify(
    language: Language,
    path: &str,
    source: &str,
    node: Node<'_>,
    name: &str,
) -> String {
    let sep = if language == Language::Rust {
        "::"
    } else {
        "."
    };
    let mut parts = Vec::new();
    if language == Language::Rust {
        let module = rust_module_path(path);
        if !module.is_empty() {
            parts.extend(module.split("::").map(ToOwned::to_owned));
        }
    }
    parts.extend(enclosing_names(language, source, node));
    parts.push(name.to_owned());
    parts.join(sep)
}

fn enclosing_names(language: Language, source: &str, node: Node<'_>) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = node.parent();
    while let Some(parent) = current {
        if let Some(name) = parent_name(language, source, parent) {
            names.push(name);
        }
        current = parent.parent();
    }
    names.reverse();
    names
}

fn parent_name(language: Language, source: &str, node: Node<'_>) -> Option<String> {
    match language {
        Language::Rust => rust_parent_name(source, node),
        Language::TypeScript | Language::Tsx | Language::JavaScript => {
            if matches!(
                node.kind(),
                "class_declaration"
                    | "class"
                    | "abstract_class_declaration"
                    | "interface_declaration"
            ) {
                field_text(source, node, "name")
            } else {
                None
            }
        }
        Language::Python => {
            if matches!(node.kind(), "class_definition" | "function_definition") {
                field_text(source, node, "name")
            } else {
                None
            }
        }
    }
}

fn rust_parent_name(source: &str, node: Node<'_>) -> Option<String> {
    match node.kind() {
        "mod_item" | "trait_item" => field_text(source, node, "name"),
        "impl_item" => impl_type_name(source, node),
        _ => None,
    }
}

/// `X` for `impl X`, `<X as Trait>` for `impl Trait for X`, so trait methods of one type stay apart.
fn impl_type_name(source: &str, node: Node<'_>) -> Option<String> {
    let ty = node.child_by_field_name("type")?;
    let name = first_type_ident(source, ty).unwrap_or_else(|| collapse_type(source, ty));
    match node.child_by_field_name("trait") {
        Some(tr) => Some(format!("<{name} as {}>", collapse_type(source, tr))),
        None => Some(name),
    }
}

fn first_type_ident(source: &str, node: Node<'_>) -> Option<String> {
    if node.kind() == "type_identifier" {
        return Some(node_text(source, node).to_owned());
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if let Some(name) = first_type_ident(source, child) {
            return Some(name);
        }
    }
    None
}

fn collapse_type(source: &str, node: Node<'_>) -> String {
    node_text(source, node)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn field_text(source: &str, node: Node<'_>, field: &str) -> Option<String> {
    let child = node.child_by_field_name(field)?;
    let text = node_text(source, child);
    if text.is_empty() {
        None
    } else {
        Some(text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::rust_module_path;

    #[test]
    fn rust_module_path_rules() {
        assert_eq!(rust_module_path("src/a/b.rs"), "a::b");
        assert_eq!(rust_module_path("src/a/mod.rs"), "a");
        assert_eq!(rust_module_path("src/lib.rs"), "");
        assert_eq!(rust_module_path("src/main.rs"), "");
        assert_eq!(rust_module_path("crates/kas-index/src/rank.rs"), "rank");
        assert_eq!(rust_module_path("foo.rs"), "foo");
    }
}
