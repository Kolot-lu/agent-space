//! Foreign task ids look missing on context pack methods.

use super::support::{create_task, pack_fx, spec_with_files};
use kas_app::services::{ContextService, MailboxService};
use kas_app::{MessageDeliverer, NoopDeliverer, ProjectScope};
use kas_domain::test_support::abs_path;
use kas_domain::{Project, ProjectId, ProjectName, TaskId};
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

use super::same_missing::hide_pair;

#[tokio::test]
async fn build_and_at_start_hide_foreign_tasks_as_missing() {
    let mut fx = pack_fx().await;
    let mailbox = Arc::new(MailboxService::new(
        fx.deps.clone(),
        Arc::new(NoopDeliverer) as Arc<dyn MessageDeliverer>,
    ));
    fx.context = ContextService::new(fx.deps.clone(), Arc::clone(&fx.memory)).with_mailbox(mailbox);
    let other = ProjectId::from_uuid(fx.deps.ids.next_uuid());
    let mut project = Project::new(
        other,
        ProjectName::new("Away").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(abs_path("context-pack-other"))
        .expect("root");
    fx.deps.projects.save(&project).await.expect("save");
    let foreign = fx
        .tasks
        .create(
            other,
            kas_domain::TaskTitle::new("Away").expect("title"),
            spec_with_files(&[]),
            kas_domain::RoleName::new("core").expect("role"),
        )
        .await
        .expect("task");
    let own = create_task(&fx, "Own", spec_with_files(&[])).await;
    let missing = TaskId::from_uuid(Uuid::from_u128(0x91));
    let scope = ProjectScope::Project(fx.project);
    hide_pair(
        &fx.context
            .build(scope, foreign.id(), None)
            .await
            .unwrap_err(),
        &fx.context.build(scope, missing, None).await.unwrap_err(),
        foreign.id(),
        missing,
    );
    hide_pair(
        &fx.context.at_start(scope, foreign.id()).await.unwrap_err(),
        &fx.context.at_start(scope, missing).await.unwrap_err(),
        foreign.id(),
        missing,
    );
    fx.context
        .build(scope, own.id(), None)
        .await
        .expect("own pack");
    let from = kas_domain::AgentId::from_uuid(fx.deps.ids.next_uuid());
    let to = kas_domain::AgentId::from_uuid(fx.deps.ids.next_uuid());
    hide_pair(
        &fx.context
            .deliver(scope, foreign.id(), to, from)
            .await
            .unwrap_err(),
        &fx.context
            .deliver(scope, missing, to, from)
            .await
            .unwrap_err(),
        foreign.id(),
        missing,
    );
}
