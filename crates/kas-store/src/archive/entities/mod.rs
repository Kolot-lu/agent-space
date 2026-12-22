//! One spec per exported entity file. Only these tables are ever read, so the
//! "never exported" list (tokens, paired clients, forge links, command runs, …)
//! holds by construction.

mod project;
mod rows;
mod specs;

pub(super) use project::project_row;
pub(super) use rows::stream_rows;
pub(super) use specs::specs_for;

/// Optional archive section an entity belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    /// Always written.
    Core,
    /// Written with `include_history`.
    History,
    /// Written with `include_index`.
    Index,
}

/// How a SQL row becomes the `data` of a JSONL line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// The single `payload` column, already the domain value's serde form.
    Payload,
    /// An object of all selected columns.
    Columns,
}

/// One JSONL file of a project directory.
pub(super) struct Spec {
    /// Path relative to the project directory.
    pub file: &'static str,
    /// Section switch.
    pub section: Section,
    /// Query with `?1` = project id. Rows are read one at a time.
    pub sql: &'static str,
    /// Row to `data` mapping.
    pub shape: Shape,
    /// TEXT columns that hold JSON and are embedded as JSON.
    pub json_cols: &'static [&'static str],
    /// Drops local-only keys from the value before writing.
    pub strip: &'static [&'static str],
}
