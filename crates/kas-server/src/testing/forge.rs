//! In-memory forge for UI harnesses.

use kas_app::{Deps, ForgeClients, ForgeService, SecretsService, TokioDelay};
use std::sync::Arc;

/// Forge service on a scripted client and in-memory links, bound to `review`.
#[must_use]
pub fn test_forge(
    deps: &Deps,
    secrets: Arc<SecretsService>,
    review: &Arc<kas_app::ReviewService>,
) -> (
    Arc<ForgeService>,
    Arc<kas_app::testing::FakeForge>,
    Arc<kas_app::testing::FakeForgeLinkRepo>,
) {
    let client = Arc::new(kas_app::testing::FakeForge::new());
    client.seed_suite();
    let links = Arc::new(kas_app::testing::FakeForgeLinkRepo::new());
    let service = ForgeService::new(
        deps.clone(),
        Arc::clone(&links) as Arc<dyn kas_app::ForgeLinkRepo>,
        secrets,
        ForgeClients::single(Arc::clone(&client) as Arc<dyn kas_app::ForgeClient>),
        Arc::new(TokioDelay),
    );
    service.bind_review(Arc::clone(review));
    review.bind_forge(Arc::clone(&service));
    (service, client, links)
}
