//! In-memory [`ContextService`] wiring shared by adapter fixtures.

use super::FakeContextSnapshotRepo;
use crate::Deps;
use crate::ports::{ContextSnapshotRepo, PlanRepo};
use crate::services::{ContextService, MailboxService, MemoryService, RulesService};
use std::sync::Arc;

/// Builds a context service over fakes: plans, rules, snapshots and mailbox.
#[must_use]
pub fn fake_context_service(
    deps: Deps,
    memory: Arc<MemoryService>,
    plans: Arc<dyn PlanRepo>,
    rules: Arc<RulesService>,
    mailbox: Arc<MailboxService>,
) -> Arc<ContextService> {
    Arc::new(
        ContextService::new(deps, memory)
            .with_plans(plans)
            .with_rules(rules)
            .with_snapshots(Arc::new(FakeContextSnapshotRepo::new()) as Arc<dyn ContextSnapshotRepo>)
            .with_mailbox(mailbox),
    )
}
