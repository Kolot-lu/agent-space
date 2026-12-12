//! Data types of the UI API (requests, responses, events) shared with the client app.
//!
//! Holds the wire DTOs for the UI API: requests, responses and events. Mapping between
//! application types and these DTOs lives only in `as-server`. This crate does not talk to the
//! network or own business rules; it is the shared contract for generated client types.
