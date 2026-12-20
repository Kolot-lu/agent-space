//! Language/ecosystem manifests.

use super::walk::{FileHit, Scan, read_hit};
use crate::error::IndexError;
use serde_json::Value;
use std::path::PathBuf;

/// Ecosystem identified by a manifest file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StackKind {
    /// `Cargo.toml`.
    Rust,
    /// `package.json`.
    Node,
    /// `pyproject.toml` or `requirements.txt`.
    Python,
    /// `go.mod`.
    Go,
    /// `pom.xml` or `build.gradle*`.
    JavaKotlin,
    /// `Package.swift`.
    Swift,
    /// `Gemfile`.
    Ruby,
    /// `composer.json`.
    Php,
    /// `*.csproj` or `*.sln`.
    Dotnet,
}

/// One discovered manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackItem {
    /// Ecosystem.
    pub kind: StackKind,
    /// Manifest path relative to the repository root.
    pub manifest: PathBuf,
    /// Package or module name when the manifest carries one.
    pub name: Option<String>,
}

/// Collects stack manifests from the walked files.
pub(crate) fn detect_stack(scan: &Scan) -> Result<Vec<StackItem>, IndexError> {
    let mut items = Vec::new();
    for file in &scan.files {
        if let Some(item) = stack_item(file)? {
            items.push(item);
        }
    }
    items.sort_by(|left, right| left.manifest.cmp(&right.manifest));
    Ok(items)
}

fn stack_item(file: &FileHit) -> Result<Option<StackItem>, IndexError> {
    let Some(kind) = kind_of(&file.name) else {
        return Ok(None);
    };
    let name = manifest_name(kind, file)?;
    Ok(Some(StackItem {
        kind,
        manifest: file.rel.clone(),
        name,
    }))
}

fn kind_of(name: &str) -> Option<StackKind> {
    match name {
        "Cargo.toml" => Some(StackKind::Rust),
        "package.json" => Some(StackKind::Node),
        "pyproject.toml" | "requirements.txt" => Some(StackKind::Python),
        "go.mod" => Some(StackKind::Go),
        "pom.xml" => Some(StackKind::JavaKotlin),
        "Package.swift" => Some(StackKind::Swift),
        "Gemfile" => Some(StackKind::Ruby),
        "composer.json" => Some(StackKind::Php),
        _ if name.starts_with("build.gradle") => Some(StackKind::JavaKotlin),
        _ if has_ext(name, "csproj") || has_ext(name, "sln") => Some(StackKind::Dotnet),
        _ => None,
    }
}

fn manifest_name(kind: StackKind, file: &FileHit) -> Result<Option<String>, IndexError> {
    match kind {
        StackKind::Node | StackKind::Php => json_name(file),
        StackKind::Rust | StackKind::Python => toml_name(file),
        StackKind::Go => go_module(file),
        StackKind::Dotnet => Ok(Some(
            file.name
                .trim_end_matches(".csproj")
                .trim_end_matches(".sln")
                .to_owned(),
        )),
        StackKind::JavaKotlin | StackKind::Swift | StackKind::Ruby => Ok(None),
    }
}

fn json_name(file: &FileHit) -> Result<Option<String>, IndexError> {
    let Some(text) = read_hit(file)? else {
        return Ok(None);
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Ok(None);
    };
    Ok(value.get("name").and_then(Value::as_str).map(str::to_owned))
}

fn toml_name(file: &FileHit) -> Result<Option<String>, IndexError> {
    Ok(read_hit(file)?.and_then(|text| quoted_assignment(&text, "name")))
}

fn go_module(file: &FileHit) -> Result<Option<String>, IndexError> {
    let Some(text) = read_hit(file)? else {
        return Ok(None);
    };
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("module ") {
            let name = rest.trim();
            if !name.is_empty() {
                return Ok(Some(name.to_owned()));
            }
        }
    }
    Ok(None)
}

fn has_ext(name: &str, ext: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(ext))
}

fn quoted_assignment(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|raw| {
        let (found, value) = raw.split_once('=')?;
        if found.trim() != key {
            return None;
        }
        let value = value.trim().trim_matches(|ch| ch == '"' || ch == '\'');
        (!value.is_empty()).then(|| value.to_owned())
    })
}
