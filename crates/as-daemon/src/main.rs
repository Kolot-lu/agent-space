//! The `agent-space` binary: composition root and command-line interface.
//!
//! Composition root and CLI for the `agent-space` binary. Wires concrete adapters, loads config
//! once and initialises tracing. Other crates stay free of binary-only glue; this crate is the
//! only place that knows every concrete type.

fn main() {}
