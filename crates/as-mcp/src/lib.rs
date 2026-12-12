//! MCP tool surface exposed to agents and external AI apps.
//!
//! Exposes the MCP tool surface for coordinators, workers and external AI apps. Tools call into
//! `as-app` use cases; this crate does not implement persistence or process control itself.
//! HTTP mounting of the MCP endpoint belongs in `as-server`.
