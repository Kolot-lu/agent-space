//! Direct invalidation of the project redactor cache.

use super::support::{fixture, new_secret, secret_value};
use kas_app::SecretRedaction;
use kas_app::ports::{SecretRepo, SecretStore};
use kas_app::testing::FakeSecretRepo;
use kas_domain::{ProjectId, Secret, SecretScope, SecretUse};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

const VALUE: &str = "fake-redact-live-value";
const MASK: &str = "‹secret:LIVE_TOKEN›";

#[tokio::test]
async fn created_secret_is_masked_without_the_bus() {
    let fx = fixture().await;
    let redaction = super::support::bind_redaction(&fx);
    redaction.ensure(fx.project).await.expect("cold");
    fx.service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "LIVE_TOKEN"),
            secret_value(VALUE),
        )
        .await
        .expect("create");
    let redactor = redaction.ensure(fx.project).await.expect("rebuild");
    assert_eq!(redactor.redact(VALUE).as_ref(), MASK);
}

#[tokio::test]
async fn stale_during_build_is_not_cached() {
    let fx = fixture().await;
    fx.service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "LIVE_TOKEN"),
            secret_value(VALUE),
        )
        .await
        .expect("create");
    let hook = Arc::new(StaleOnceRepo::new(Arc::clone(&fx.secrets)));
    let redaction = SecretRedaction::new(
        Arc::clone(&hook) as Arc<dyn SecretRepo>,
        Arc::clone(&fx.store) as Arc<dyn SecretStore>,
        Arc::clone(&fx.deps.agents),
    );
    hook.bind(Arc::clone(&redaction));
    redaction.ensure(fx.project).await.expect("raced");
    assert_eq!(redaction.build_count(), 1);
    redaction.ensure(fx.project).await.expect("rebuild");
    assert_eq!(redaction.build_count(), 2);
}

struct StaleOnceRepo {
    inner: Arc<FakeSecretRepo>,
    redaction: OnceLock<Arc<SecretRedaction>>,
    fired: AtomicBool,
}

impl StaleOnceRepo {
    fn new(inner: Arc<FakeSecretRepo>) -> Self {
        Self {
            inner,
            redaction: OnceLock::new(),
            fired: AtomicBool::new(false),
        }
    }

    fn bind(&self, redaction: Arc<SecretRedaction>) {
        let _ = self.redaction.set(redaction);
    }
}

#[async_trait::async_trait]
impl SecretRepo for StaleOnceRepo {
    async fn save(&self, secret: &Secret) -> kas_app::AppResult<()> {
        self.inner.save(secret).await
    }

    async fn get(&self, id: kas_domain::SecretId) -> kas_app::AppResult<Option<Secret>> {
        self.inner.get(id).await
    }

    async fn list_by_project(&self, project: ProjectId) -> kas_app::AppResult<Vec<Secret>> {
        let items = self.inner.list_by_project(project).await?;
        if !self.fired.swap(true, Ordering::SeqCst)
            && let Some(redaction) = self.redaction.get()
        {
            redaction.mark_stale(project);
        }
        Ok(items)
    }

    async fn delete(&self, id: kas_domain::SecretId) -> kas_app::AppResult<()> {
        self.inner.delete(id).await
    }

    async fn record_use(&self, used: &SecretUse) -> kas_app::AppResult<()> {
        self.inner.record_use(used).await
    }

    async fn list_uses(
        &self,
        project: ProjectId,
        limit: usize,
    ) -> kas_app::AppResult<Vec<SecretUse>> {
        self.inner.list_uses(project, limit).await
    }
}
