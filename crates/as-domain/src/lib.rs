//! Pure domain model of Agent Space: identifiers, entities, state machines and domain events.
//!
//! Owns the pure model: typed identifiers, entities, status enums with transitions, and domain
//! events. Depends on no other workspace crate and performs no I/O or async work. Status changes
//! go through domain transitions only; adapters and use cases consume these types, they do not
//! redefine them.
