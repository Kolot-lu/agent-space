//! L2 normalisation and dimension checks for embedding vectors.

use crate::error::{EmbedError, local_error};

/// L2-normalises `vector` in place.
///
/// A zero vector is replaced with the first basis vector so the output still has unit length.
pub(crate) fn l2_normalise(vector: &mut [f32]) {
    let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if !norm.is_finite() || norm == 0.0 {
        vector.fill(0.0);
        if let Some(first) = vector.first_mut() {
            *first = 1.0;
        }
        return;
    }
    for value in vector {
        *value /= norm;
    }
}

/// Empty input maps to an empty output without loading a model.
#[must_use]
pub(crate) fn empty_output(texts: &[String]) -> Option<Vec<Vec<f32>>> {
    texts.is_empty().then(Vec::new)
}

/// Checks that `vectors` match `expected` count and `dim`, then L2-normalises each row.
///
/// # Errors
/// Returns when the count or a row length does not match.
pub(crate) fn normalise_batch(
    mut vectors: Vec<Vec<f32>>,
    expected: usize,
    dim: u32,
) -> Result<Vec<Vec<f32>>, EmbedError> {
    if vectors.len() != expected {
        return Err(local_error(format!(
            "embedder returned {} vectors for {expected} texts",
            vectors.len()
        )));
    }
    let dim = dim as usize;
    for vector in &mut vectors {
        if vector.len() != dim {
            return Err(local_error(format!(
                "embedder returned dimension {} (expected {dim})",
                vector.len()
            )));
        }
        l2_normalise(vector);
    }
    Ok(vectors)
}

#[cfg(test)]
mod tests {
    use super::{l2_normalise, normalise_batch};

    fn l2_norm(vector: &[f32]) -> f64 {
        vector
            .iter()
            .map(|value| f64::from(*value) * f64::from(*value))
            .sum::<f64>()
            .sqrt()
    }

    #[test]
    fn normalise_gives_unit_length() {
        let mut vector = vec![3.0, 4.0];
        l2_normalise(&mut vector);
        assert!((l2_norm(&vector) - 1.0).abs() < 1e-6);
        assert!((vector[0] - 0.6).abs() < 1e-6);
        assert!((vector[1] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn zero_vector_becomes_first_basis() {
        let mut vector = vec![0.0, 0.0, 0.0];
        l2_normalise(&mut vector);
        assert_eq!(vector, vec![1.0, 0.0, 0.0]);
    }

    #[test]
    fn batch_rejects_wrong_dimension() {
        let result = normalise_batch(vec![vec![1.0, 0.0]], 1, 3);
        assert!(result.is_err());
    }
}
