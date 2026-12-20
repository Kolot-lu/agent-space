//! Plan service wired at the composition root.

use kas_app::{Deps, PlanService};
use kas_store::Store;
use std::sync::Arc;

/// Builds the process-wide plan service over SQLite `PlanRepo`.
pub(super) fn build_plan(deps: &Deps, store: &Store) -> Arc<PlanService> {
    Arc::new(PlanService::new(
        deps.clone(),
        Arc::new(store.plans()),
        Arc::new(store.memory()),
    ))
}
