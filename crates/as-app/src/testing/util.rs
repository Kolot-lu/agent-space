//! Shared helpers for in-memory fakes.

use std::sync::{Mutex, MutexGuard};
use time::OffsetDateTime;

/// Locks a mutex, recovering from poison instead of panicking.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Sorts items by creation time, then by id.
pub(crate) fn sort_by_created_then_id<T, Id: Ord>(
    items: &mut [T],
    created_at: impl Fn(&T) -> OffsetDateTime,
    id: impl Fn(&T) -> Id,
) {
    items.sort_by(|left, right| {
        created_at(left)
            .cmp(&created_at(right))
            .then_with(|| id(left).cmp(&id(right)))
    });
}
