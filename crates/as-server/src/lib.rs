//! HTTP server: the MCP endpoint and the WebSocket UI API.
//!
//! Serves the HTTP surface: the MCP endpoint and the WebSocket UI API. Mapping between
//! application types and `as-protocol` DTOs lives only in this crate's mapping module. It does
//! not own domain rules or compose the process binary.
