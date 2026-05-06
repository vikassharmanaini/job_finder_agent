use std::time::Duration;

use chrono::Utc;
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::metrics;

pub struct BudgetTracker;

impl BudgetTracker {
    pub async fn ensure_budget(pool: &SqlitePool, user_id: i64, cap_usd: f64) -> AppResult<()> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let row: Option<(f64,)> = sqlx::query_as(
            "SELECT COALESCE(SUM(cost_usd), 0) FROM token_usage WHERE user_id = ? AND date = ?",
        )
        .bind(user_id)
        .bind(&today)
        .fetch_optional(pool)
        .await?;
        let spent = row.map(|r| r.0).unwrap_or(0.0);
        if spent >= cap_usd {
            return Err(AppError::Other(format!(
                "daily token budget exceeded ({spent:.4} >= {cap_usd})"
            )));
        }
        Ok(())
    }

    pub async fn record_usage(
        pool: &SqlitePool,
        user_id: i64,
        tokens_in: u32,
        tokens_out: u32,
        cost_usd: f64,
    ) -> AppResult<()> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        sqlx::query(
            r#"INSERT INTO token_usage (user_id, date, tokens_in, tokens_out, cost_usd)
               VALUES (?, ?, ?, ?, ?)
               ON CONFLICT(user_id, date) DO UPDATE SET
                 tokens_in = tokens_in + excluded.tokens_in,
                 tokens_out = tokens_out + excluded.tokens_out,
                 cost_usd = cost_usd + excluded.cost_usd"#,
        )
        .bind(user_id)
        .bind(&today)
        .bind(tokens_in as i64)
        .bind(tokens_out as i64)
        .bind(cost_usd)
        .execute(pool)
        .await?;
        metrics::TOKENS_SPENT_TOTAL.inc_by((tokens_in + tokens_out) as u64);
        Ok(())
    }
}

/// Rough USD estimate when OpenRouter omits cost (very approximate).
pub fn estimate_cost_usd(model: &str, tokens_in: u32, tokens_out: u32) -> f64 {
    let (_in_m, _out_m) = if model.contains("haiku") {
        (1.0, 5.0)
    } else if model.contains("sonnet") {
        (3.0, 15.0)
    } else if model.contains("mistral") || model.contains("llama") || model.contains("meta-llama")
    {
        (0.05, 0.15)
    } else {
        (0.2, 0.6)
    };
    // per 1M tokens / 1e6
    let tin = tokens_in as f64 / 1_000_000.0;
    let tout = tokens_out as f64 / 1_000_000.0;
    tin * _in_m + tout * _out_m
}

pub async fn retry_http<F, Fut, T, E>(mut f: F, attempts: u32) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
    E: std::fmt::Display,
{
    let mut delay = Duration::from_millis(400);
    for i in 0..attempts {
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) => {
                if i + 1 == attempts {
                    return Err(e);
                }
                tracing::warn!("retry after error {e}, sleeping {:?}", delay);
                tokio::time::sleep(delay).await;
                delay = Duration::from_millis((delay.as_millis() as u64).saturating_mul(2).min(30_000));
            }
        }
    }
    unreachable!()
}
