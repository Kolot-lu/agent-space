//! Starter templates and removal.

use super::support::fixture;
use kas_app::{AppError, STARTER_PREFIX, TemplateOrigin};

#[tokio::test]
async fn starters_ship_with_real_content() {
    let fx = fixture().await;
    let listed = fx.templates.list().await.expect("list");
    let names: Vec<_> = listed.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["Rust service (axum + Postgres)", "Next.js app"]);
    for item in &listed {
        assert!(item.id.starts_with(STARTER_PREFIX));
        assert_eq!(item.origin, TemplateOrigin::Starter);
        let counts = item.counts;
        assert!(counts.roles >= 3 && counts.rules >= 5 && counts.mcp_servers >= 1);
        assert!(counts.skills >= 1);
        let full = fx.templates.get(&item.id).await.expect("get");
        assert_eq!(full.summary, *item);
        assert!(
            full.doc
                .roles
                .iter()
                .all(|role| role.instructions.is_some())
        );
    }
}

#[tokio::test]
async fn starter_mcp_servers_keep_secrets_out_of_the_file() {
    let fx = fixture().await;
    let rust = fx.templates.get("starter-rust-service").await.expect("get");
    let text = serde_json::to_string(&rust.doc.mcp_servers).expect("json");
    assert!(text.contains("\"$secret\":\"DATABASE_URL\""), "{text}");
}

#[tokio::test]
async fn starters_cannot_be_removed_and_unknown_ids_are_not_found() {
    let fx = fixture().await;
    let refused = fx
        .templates
        .remove("starter-nextjs-app")
        .await
        .expect_err("starter");
    assert!(matches!(refused, AppError::Validation(text) if text.contains("cannot be removed")));
    assert!(fx.templates.get("starter-nextjs-app").await.is_ok());
    let missing = fx.templates.remove("nope").await.expect_err("missing");
    assert!(matches!(missing, AppError::NotFound { .. }));
    assert!(matches!(
        fx.templates.get("nope").await,
        Err(AppError::NotFound { .. })
    ));
}

#[tokio::test]
async fn imported_templates_can_be_removed() {
    let fx = fixture().await;
    let path = fx.write("one.kastemplate", r#"{"format":1,"name":"One"}"#);
    let id = fx.import_file(&path).await;
    assert_eq!(fx.templates.list().await.expect("list").len(), 3);
    fx.templates.remove(&id).await.expect("remove");
    assert_eq!(fx.templates.list().await.expect("list").len(), 2);
    assert!(matches!(
        fx.templates.get(&id).await,
        Err(AppError::NotFound { .. })
    ));
}
