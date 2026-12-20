//! Shared helpers for in-memory fakes.

use time::OffsetDateTime;

pub(crate) use crate::services::lock;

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
