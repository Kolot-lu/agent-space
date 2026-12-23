//! Screenshot capture, listing and settings on fakes.

use super::support::{Fx, fixture, socket};
use kas_app::{AppError, AttachmentService, ProjectScope, ScreenshotRequest};
use kas_domain::BindScope;
use std::time::Duration;

fn serve(fx: &Fx, argv: &[&str], port: u16) {
    fx.root(fx.a, &[100], &[]);
    fx.procs.set(100, 1, None, &["agent"]);
    fx.procs.set(200, 100, None, argv);
    fx.listening
        .set(vec![socket(200, port, BindScope::Loopback)]);
}

fn request(port: u16) -> ScreenshotRequest {
    ScreenshotRequest {
        port,
        ..ScreenshotRequest::default()
    }
}

#[tokio::test]
async fn capture_stores_the_png_and_links_it() {
    let fx = fixture().await;
    serve(&fx, &["node", "vite"], 5173);
    fx.clock
        .set(time::OffsetDateTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000));
    let shot = fx
        .service
        .capture(ProjectScope::Owner, fx.a, request(5173))
        .await
        .unwrap();
    assert_eq!(shot.name(), "preview-5173-20010909-014640.png");
    assert_eq!(shot.mime(), "image/png");
    assert_eq!(
        fx.taker.captures(),
        vec![("http://127.0.0.1:5173/".to_owned(), (1440, 900), 1500)]
    );
    let bytes = AttachmentService::new(fx.deps.clone())
        .image_content(ProjectScope::Owner, shot.id())
        .await
        .unwrap();
    assert_eq!(bytes.1, b"\x89PNG fake".to_vec());
    let links = fx.repo.links();
    assert_eq!(links.len(), 1);
    assert_eq!((links[0].attachment, links[0].agent), (shot.id(), fx.a));
    assert_eq!((links[0].port, links[0].path.as_str()), (5173, "/"));
}

#[tokio::test]
async fn size_path_and_wait_are_applied_and_clamped() {
    let fx = fixture().await;
    serve(&fx, &["node", "vite"], 5173);
    let wide = ScreenshotRequest {
        port: 5173,
        path: Some("/docs?x=1".into()),
        width: Some(10_000),
        height: Some(1),
        wait_ms: Some(50),
    };
    fx.service
        .capture(ProjectScope::Owner, fx.a, wide)
        .await
        .unwrap();
    assert_eq!(
        fx.taker.captures(),
        vec![("http://127.0.0.1:5173/docs?x=1".to_owned(), (3840, 240), 50)]
    );
    let bad = ScreenshotRequest {
        path: Some("docs".into()),
        ..request(5173)
    };
    let err = fx
        .service
        .capture(ProjectScope::Owner, fx.a, bad)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn unlisted_stopped_and_database_ports_are_refused() {
    let fx = fixture().await;
    serve(&fx, &["postgres"], 5432);
    let missing = fx
        .service
        .capture(ProjectScope::Owner, fx.a, request(9999))
        .await
        .unwrap_err();
    assert!(matches!(missing, AppError::NotFound { .. }));
    let other_agent = fx
        .service
        .capture(ProjectScope::Owner, fx.b, request(5432))
        .await
        .unwrap_err();
    assert!(matches!(other_agent, AppError::NotFound { .. }));
    let database = fx
        .service
        .capture(ProjectScope::Owner, fx.a, request(5432))
        .await
        .unwrap_err();
    assert!(
        matches!(database, AppError::Validation(ref text) if text == "Databases have no page to capture.")
    );
    fx.listening.set(Vec::new());
    let stopped = fx
        .service
        .capture(ProjectScope::Owner, fx.a, request(5432))
        .await
        .unwrap_err();
    assert!(matches!(stopped, AppError::NotFound { .. }));
    assert_eq!(fx.taker.captures().len(), 0);
}

#[tokio::test]
async fn no_browser_names_the_device() {
    let fx = fixture().await;
    serve(&fx, &["node", "vite"], 5173);
    fx.taker.set_browser(None);
    let err = fx
        .service
        .capture(ProjectScope::Owner, fx.a, request(5173))
        .await
        .unwrap_err();
    let expected = "No Chrome, Chromium or Edge found on test-device. Install one or set Preview → Browser path.";
    assert!(matches!(err, AppError::Validation(ref text) if text == expected));
    assert_eq!(
        fx.service.browser_report().await.unwrap(),
        Err(expected.to_owned())
    );
    fx.taker.set_browser(Some("/fake/browser"));
    assert_eq!(
        fx.service.browser_report().await.unwrap(),
        Ok("/fake/browser".to_owned())
    );
}

#[tokio::test]
async fn the_browser_override_reaches_the_taker() {
    let fx = fixture().await;
    serve(&fx, &["node", "vite"], 5173);
    assert_eq!(fx.service.browser_path().await.unwrap(), None);
    let stored = fx
        .service
        .set_browser_path(Some("  /opt/chrome  ".into()))
        .await
        .unwrap();
    assert_eq!(stored.as_deref(), Some("/opt/chrome"));
    fx.service
        .capture(ProjectScope::Owner, fx.a, request(5173))
        .await
        .unwrap();
    assert_eq!(fx.taker.overrides(), vec![Some("/opt/chrome".to_owned())]);
    assert_eq!(
        fx.service
            .set_browser_path(Some(String::new()))
            .await
            .unwrap(),
        None
    );
    assert_eq!(fx.service.browser_path().await.unwrap(), None);
}

#[tokio::test]
async fn screenshots_list_newest_first_with_a_limit() {
    let fx = fixture().await;
    serve(&fx, &["node", "vite"], 5173);
    let mut taken = Vec::new();
    for n in 1..=3_u8 {
        fx.clock.advance(Duration::from_secs(60));
        fx.taker.set_png(&[n]);
        let shot = fx
            .service
            .capture(ProjectScope::Owner, fx.a, request(5173))
            .await
            .unwrap();
        taken.push(shot.id());
    }
    let all = fx
        .service
        .list_screenshots(ProjectScope::Owner, fx.a, 10)
        .await
        .unwrap();
    let ids: Vec<_> = all.iter().map(kas_domain::Attachment::id).collect();
    assert_eq!(ids, vec![taken[2], taken[1], taken[0]]);
    let two = fx
        .service
        .list_screenshots(ProjectScope::Owner, fx.a, 2)
        .await
        .unwrap();
    assert_eq!(two.len(), 2);
    let none = fx
        .service
        .list_screenshots(ProjectScope::Owner, fx.b, 10)
        .await
        .unwrap();
    assert_eq!(none.len(), 0);
    let unknown = kas_domain::AgentId::from_uuid(uuid::Uuid::from_u128(999));
    let err = fx
        .service
        .list_screenshots(ProjectScope::Owner, unknown, 10)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound { .. }));
}
