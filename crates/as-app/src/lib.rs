//! Application layer: use cases and the ports (traits) that adapters implement.
//!
//! Defines application services and the port traits that adapters fulfil. Depends only on
//! `as-domain`. Keeps storage, process, network and provider details out of public signatures;
//! concrete adapters live in their own crates and wire in through these ports.
