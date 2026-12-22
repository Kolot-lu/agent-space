//! One spec per exported entity file. Only these tables are ever read, so the
//! "never exported" list (tokens, paired clients, forge links, command runs, …)
//! holds by construction.

pub(super) mod derive;
mod project;
mod rows;
mod specs;
mod specs_history;
mod vectors;

pub(super) use project::project_row;
pub(super) use rows::{pairs, stream_rows};
pub(super) use specs::{all_specs, specs_for};
pub(super) use vectors::stream_vectors;

/// Optional archive section an entity belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::archive) enum Section {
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

/// Where the parameters of one insert come from.
#[derive(Clone, Copy)]
pub(super) enum Bind {
    /// `?1` is the target project id; `?2..` are these keys of the row (`""` is the whole row).
    Keys(&'static [&'static str]),
    /// All parameters come from the typed row, the way its repository stores it.
    Typed(derive::Derive),
}

/// One insert statement run for every row of a file on import.
#[derive(Clone, Copy)]
pub(super) struct Load {
    /// Statement text.
    pub sql: &'static str,
    /// Parameter source.
    pub bind: Bind,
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
    /// Inserts that store a row of this file, in order.
    pub loads: &'static [Load],
    /// Rewrites a row on import so it starts fresh on this device.
    pub fresh: Option<fn(&mut serde_json::Value)>,
}
