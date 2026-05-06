use std::sync::Arc;
use std::time::Duration;

use teloxide::prelude::*;

use job_finder_agent::bot::run_bot;
use job_finder_agent::config::Config;
use job_finder_agent::db::connect;
use job_finder_agent::metrics;
use job_finder_agent::resume::ResumeEmbedder;
use job_finder_agent::scheduler::tick_cycle;
use job_finder_agent::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cfg = Config::from_env().map_err(|e| anyhow::anyhow!("{e}"))?;
    let pool = connect(&cfg.database_url).await.map_err(|e| anyhow::anyhow!("{e}"))?;
    let embedder = ResumeEmbedder::new().map_err(|e| anyhow::anyhow!("{e}"))?;
    let state = Arc::new(AppState::new(cfg, pool, embedder).map_err(|e| anyhow::anyhow!("{e}"))?);

    metrics::register_defaults();
    let bind = state.cfg.metrics_bind.clone();
    tokio::spawn(async move {
        if let Err(e) = metrics::serve(&bind).await {
            tracing::error!("metrics server: {e}");
        }
    });

    let bot = Bot::new(state.cfg.telegram_bot_token.clone());
    let sched_state = state.clone();
    let sched_bot = bot.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300));
        loop {
            interval.tick().await;
            if let Err(e) = tick_cycle(&sched_state, &sched_bot).await {
                tracing::warn!("scheduler tick: {e}");
            }
        }
    });

    run_bot(bot, state).await;
    Ok(())
}
