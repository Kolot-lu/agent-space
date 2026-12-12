//! Agent providers: the ACP client, provider profiles and the headless fallback.
//!
//! Owns the ACP client, per-provider profiles (binaries, args, capabilities) and the headless
//! fallback path. CLI flags and ACP message shapes for talking to agents live only here. Process
//! spawning still goes through `as-runtime`; this crate does not supervise OS processes itself.
