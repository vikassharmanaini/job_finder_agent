use fastembed::{EmbeddingModel, InitOptions, TextEmbedding};

use crate::error::{AppError, AppResult};

pub struct ResumeEmbedder {
    model: TextEmbedding,
}

impl ResumeEmbedder {
    pub fn new() -> AppResult<Self> {
        let model = TextEmbedding::try_new(
            InitOptions::new(EmbeddingModel::BGESmallENV15).with_show_download_progress(true),
        )
        .map_err(|e| AppError::Other(e.to_string()))?;
        Ok(Self { model })
    }

    pub fn embed_passage(&self, text: &str) -> AppResult<Vec<f32>> {
        let v = self
            .model
            .embed(vec![format!("passage: {text}")], None)
            .map_err(|e| AppError::Other(e.to_string()))?;
        v.into_iter()
            .next()
            .ok_or_else(|| AppError::Other("empty embedding".into()))
    }

    pub fn embed_query(&self, text: &str) -> AppResult<Vec<f32>> {
        let v = self
            .model
            .embed(vec![format!("query: {text}")], None)
            .map_err(|e| AppError::Other(e.to_string()))?;
        v.into_iter()
            .next()
            .ok_or_else(|| AppError::Other("empty embedding".into()))
    }
}
