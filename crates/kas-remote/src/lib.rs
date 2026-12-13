//! Device identity, pairing and transports for controlling remote daemons.
//!
//! Owns device identity, pairing and transports used to control remote daemons. UI clients talk
//! to each device through the same API client code path; this crate does not render UI or own
//! local process supervision.
