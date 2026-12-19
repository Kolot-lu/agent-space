//! Optional HTTP embedder (Voyage-style JSON API). Off by default.

use crate::error::{EmbedError, http_error, into_app_result};
use crate::lock::lock;
use crate::vector::normalise_batch;
use kas_app::AppResult;
use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use kas_domain::SecretValue;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;

const HTTP_BATCH: usize = 64;
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

/// Settings for [`HttpEmbedder`].
#[derive(Clone)]
pub struct HttpEmbedderConfig {
    /// Full embeddings endpoint URL.
    pub endpoint: reqwest::Url,
    /// API key sent as a bearer token. Never logged.
    pub api_key: SecretValue,
    /// Remote model name.
    pub model: String,
    /// Expected vector dimension.
    pub dim: u32,
}

impl std::fmt::Debug for HttpEmbedderConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HttpEmbedderConfig")
            .field("endpoint", &self.endpoint)
            .field("api_key", &self.api_key)
            .field("model", &self.model)
            .field("dim", &self.dim)
            .finish()
    }
}

/// Embedder that calls a Voyage-style HTTP API.
pub struct HttpEmbedder {
    config: HttpEmbedderConfig,
    client: reqwest::Client,
    status: Mutex<EmbedderStatus>,
}

impl HttpEmbedder {
    /// Builds an HTTP embedder. The model is treated as ready immediately.
    ///
    /// # Errors
    /// Returns when the HTTP client cannot be constructed or the config is invalid.
    pub fn new(config: HttpEmbedderConfig) -> Result<Self, kas_app::AppError> {
        validate_config(&config).map_err(EmbedError::into_app)?;
        let client = reqwest::Client::builder()
            .use_rustls_tls()
            .timeout(HTTP_TIMEOUT)
            .build()
            .map_err(|_| kas_app::AppError::Provider("http embedder client failed".into()))?;
        Ok(Self {
            config,
            client,
            status: Mutex::new(EmbedderStatus::Ready),
        })
    }

    fn set_status(&self, status: EmbedderStatus) {
        *lock(&self.status) = status;
    }

    async fn embed_batches(
        &self,
        texts: &[String],
        mode: EmbedMode,
    ) -> Result<Vec<Vec<f32>>, EmbedError> {
        let mut output = Vec::with_capacity(texts.len());
        for batch in texts.chunks(HTTP_BATCH) {
            let vectors = self.post_batch(batch, mode).await?;
            output.extend(vectors);
        }
        normalise_batch(output, texts.len(), self.config.dim)
    }

    async fn post_batch(
        &self,
        batch: &[String],
        mode: EmbedMode,
    ) -> Result<Vec<Vec<f32>>, EmbedError> {
        let body = EmbedRequest {
            input: batch,
            model: &self.config.model,
            input_type: input_type(mode),
        };
        let response = self
            .client
            .post(self.config.endpoint.clone())
            .bearer_auth(self.config.api_key.expose())
            .json(&body)
            .send()
            .await
            .map_err(|_| http_error("embedding HTTP request failed"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(http_error(format!(
                "embedding HTTP request failed with status {}",
                status.as_u16()
            )));
        }
        let payload: EmbedResponse = response
            .json()
            .await
            .map_err(|_| http_error("embedding HTTP response was not valid JSON"))?;
        decode_embeddings(payload, batch.len())
    }
}

#[async_trait::async_trait]
impl Embedder for HttpEmbedder {
    fn model(&self) -> EmbedModel {
        EmbedModel {
            id: self.config.model.clone(),
            dim: self.config.dim,
        }
    }

    async fn status(&self) -> EmbedderStatus {
        lock(&self.status).clone()
    }

    async fn embed(&self, texts: &[String], mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        match self.embed_batches(texts, mode).await {
            Ok(vectors) => {
                self.set_status(EmbedderStatus::Ready);
                Ok(vectors)
            }
            Err(error) => {
                self.set_status(EmbedderStatus::Failed {
                    reason: error.to_string(),
                });
                into_app_result(Err(error))
            }
        }
    }
}

#[derive(Serialize)]
struct EmbedRequest<'a> {
    input: &'a [String],
    model: &'a str,
    input_type: &'static str,
}

#[derive(Deserialize)]
struct EmbedResponse {
    data: Vec<EmbedRow>,
}

#[derive(Deserialize)]
struct EmbedRow {
    embedding: Vec<f32>,
    #[serde(default)]
    index: Option<usize>,
}

fn input_type(mode: EmbedMode) -> &'static str {
    match mode {
        EmbedMode::Query => "query",
        EmbedMode::Document => "document",
    }
}

fn decode_embeddings(payload: EmbedResponse, expected: usize) -> Result<Vec<Vec<f32>>, EmbedError> {
    if payload.data.len() != expected {
        return Err(http_error(format!(
            "embedding HTTP response had {} rows for {expected} texts",
            payload.data.len()
        )));
    }
    let mut rows = payload.data;
    if rows.iter().all(|row| row.index.is_some()) {
        rows.sort_by_key(|row| row.index.unwrap_or(usize::MAX));
    }
    Ok(rows.into_iter().map(|row| row.embedding).collect())
}

fn validate_config(config: &HttpEmbedderConfig) -> Result<(), EmbedError> {
    if config.model.trim().is_empty() {
        return Err(http_error("http embedder model must not be empty"));
    }
    if config.dim == 0 {
        return Err(http_error("http embedder dimension must be greater than 0"));
    }
    Ok(())
}
