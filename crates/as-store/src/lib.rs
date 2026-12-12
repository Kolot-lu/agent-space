//! SQLite persistence: repository port implementations and schema migrations.
//!
//! Implements repository ports against SQLite and owns schema migrations. All SQL stays here.
//! Other crates call through ports and never issue queries or hold connection types themselves.
