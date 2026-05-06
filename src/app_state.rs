use std::sync::Arc;

use sqlx::SqlitePool;
use tokio::sync::Mutex;

use crate::config::Config;
use crate::orchestrator::Orchestrator;
use crate::resume::ResumeEmbedder;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub pool: SqlitePool,
    pub http: reqwest::Client,
    pub orchestrator: Arc<Orchestrator>,
    pub embedder: Arc<Mutex<ResumeEmbedder>>,
}

impl AppState {
    pub fn new(
        cfg: Config,
        pool: SqlitePool,
        embedder: ResumeEmbedder,
    ) -> Result<Self, crate::error::AppError> {
        let cfg = Arc::new(cfg);
        let http = reqwest::Client::builder()
            .user_agent("job-finder-agent/0.1")
            .timeout(std::time::Duration::from_secs(120))
            .build()?;
        let orchestrator = Arc::new(Orchestrator::new(cfg.clone(), http.clone()));
        Ok(Self {
            cfg,
            pool,
            http,
            orchestrator,
            embedder: Arc::new(Mutex::new(embedder)),
        })
    }
}
