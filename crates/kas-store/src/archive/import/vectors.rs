//! `index/vectors.jsonl`: embeddings of the project's search chunks.

use super::Job;
use super::lines::for_each_row;
use crate::repos::store_vector;
use kas_app::ports::EmbedModel;
use kas_app::{AppError, AppResult};
use rusqlite::Transaction;
use serde_json::Value;
use std::path::Path;

impl Job<'_> {
    /// Re-inserts every archived vector; returns how many were written.
    pub(super) fn load_vectors(
        &self,
        tx: &Transaction<'_>,
        path: &Path,
        file: &str,
    ) -> AppResult<u64> {
        let mut written = 0;
        for_each_row(path, file, self.upgrade, |row| {
            let text = |key: &str| row.get(key).and_then(Value::as_str);
            let dim = row
                .get("dim")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok());
            let (Some(model), Some(dim), Some(key), Some(kind)) =
                (text("model"), dim, text("chunk_key"), text("kind"))
            else {
                return Err(AppError::Validation(format!(
                    "{file}: malformed vector row"
                )));
            };
            let vector: Vec<f32> = row
                .get("embedding")
                .and_then(Value::as_array)
                .ok_or_else(|| AppError::Validation(format!("{file}: row has no embedding")))?
                .iter()
                .map(|item| serde_json::from_value::<f32>(item.clone()).ok())
                .collect::<Option<_>>()
                .ok_or_else(|| AppError::Validation(format!("{file}: embedding is not numbers")))?;
            let model = EmbedModel {
                id: model.to_owned(),
                dim,
            };
            store_vector(tx, &self.target, &model, key, kind, &vector)?;
            written += 1;
            Ok(())
        })?;
        Ok(written)
    }
}
