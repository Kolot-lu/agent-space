//! HTTP embedder against a local axum server.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use kas_app::ports::{EmbedMode, Embedder, EmbedderStatus};
use kas_domain::SecretValue;
use kas_embed::{HttpEmbedder, HttpEmbedderConfig};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const DIM: u32 = 4;
const KEY: &str = "test-embed-key";

#[derive(Clone, Default)]
struct Recorded {
    bodies: Arc<Mutex<Vec<Value>>>,
    auths: Arc<Mutex<Vec<String>>>,
    fail: Arc<Mutex<bool>>,
}

#[derive(Deserialize)]
struct RequestBody {
    input: Vec<String>,
    model: String,
    input_type: String,
}

#[tokio::test]
async fn http_embedder_posts_batches_and_normalises() {
    let recorded = Recorded::default();
    let endpoint = spawn_server(recorded.clone()).await;
    let embedder = embedder(&endpoint);
    assert_eq!(embedder.status().await, EmbedderStatus::Ready);

    let texts: Vec<String> = (0..70).map(|index| format!("doc-{index}")).collect();
    let vectors = embedder
        .embed(&texts, EmbedMode::Document)
        .await
        .expect("http batch embed");
    assert_eq!(vectors.len(), 70);
    for vector in &vectors {
        assert_eq!(vector.len(), DIM as usize);
        let squared: f32 = vector.iter().copied().map(|value| value * value).sum();
        assert!((squared.sqrt() - 1.0).abs() < 1e-5);
    }

    let bodies = recorded.bodies.lock().expect("bodies");
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0]["model"], "voyage-code-3");
    assert_eq!(bodies[0]["input_type"], "document");
    assert_eq!(bodies[0]["input"].as_array().map(Vec::len), Some(64));
    assert_eq!(bodies[1]["input"].as_array().map(Vec::len), Some(6));
    let auths = recorded.auths.lock().expect("auths");
    assert!(auths.iter().all(|value| value == "Bearer test-embed-key"));
}

#[tokio::test]
async fn query_mode_sets_input_type() {
    let recorded = Recorded::default();
    let endpoint = spawn_server(recorded.clone()).await;
    let embedder = embedder(&endpoint);
    let result = embedder.embed(&["find me".into()], EmbedMode::Query).await;
    assert!(result.is_ok());
    let bodies = recorded.bodies.lock().expect("bodies");
    assert_eq!(bodies[0]["input_type"], "query");
}

#[tokio::test]
async fn http_error_hides_api_key_and_sets_failed() {
    let recorded = Recorded::default();
    *recorded.fail.lock().expect("fail") = true;
    let endpoint = spawn_server(recorded).await;
    let embedder = embedder(&endpoint);
    let error = embedder.embed(&["x".into()], EmbedMode::Document).await;
    assert!(error.is_err());
    let Err(error) = error else {
        return;
    };
    let message = error.to_string();
    assert!(!message.contains(KEY));
    assert!(matches!(
        embedder.status().await,
        EmbedderStatus::Failed { .. }
    ));
}

async fn spawn_server(recorded: Recorded) -> String {
    let app = Router::new()
        .route("/v1/embeddings", post(handle))
        .with_state(recorded);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}/v1/embeddings")
}

async fn handle(
    State(recorded): State<Recorded>,
    headers: HeaderMap,
    Json(body): Json<RequestBody>,
) -> Result<Json<Value>, StatusCode> {
    if let Some(value) = headers.get(axum::http::header::AUTHORIZATION)
        && let Ok(text) = value.to_str()
    {
        recorded.auths.lock().expect("auths").push(text.to_owned());
    }
    recorded.bodies.lock().expect("bodies").push(json!({
        "input": body.input,
        "model": body.model,
        "input_type": body.input_type,
    }));
    if *recorded.fail.lock().expect("fail") {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let data: Vec<Value> = body
        .input
        .iter()
        .enumerate()
        .map(|(index, _text)| {
            json!({
                "object": "embedding",
                "index": index,
                "embedding": [2.0, 2.0, 0.0, 0.0],
            })
        })
        .rev()
        .collect();
    Ok(Json(json!({ "data": data })))
}

fn embedder(endpoint: &str) -> HttpEmbedder {
    let endpoint = endpoint.parse().expect("endpoint");
    let api_key = SecretValue::new(KEY).expect("key");
    HttpEmbedder::new(HttpEmbedderConfig {
        endpoint,
        api_key,
        model: "voyage-code-3".into(),
        dim: DIM,
    })
    .expect("embedder")
}
