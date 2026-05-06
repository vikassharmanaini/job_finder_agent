use std::sync::Arc;

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde_json::json;

use super::budget::{estimate_cost_usd, retry_http, BudgetTracker};
use super::router::{ChatCompletionResponse, TaskKind, Usage};
use crate::config::Config;
use crate::error::{AppError, AppResult};

const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";

pub struct Orchestrator {
    cfg: Arc<Config>,
    client: reqwest::Client,
}

impl Orchestrator {
    pub fn new(cfg: Arc<Config>, client: reqwest::Client) -> Self {
        Self { cfg, client }
    }

    pub async fn chat(
        &self,
        user_id: i64,
        pool: &sqlx::SqlitePool,
        model: &str,
        system: &str,
        user: &str,
        json_object: bool,
    ) -> AppResult<String> {
        BudgetTracker::ensure_budget(pool, user_id, self.cfg.daily_token_budget_usd).await?;

        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {}", self.cfg.openrouter_api_key))
                .map_err(|e| AppError::Other(e.to_string()))?,
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(
            "HTTP-Referer",
            HeaderValue::from_str(&self.cfg.openrouter_http_referer)
                .map_err(|e| AppError::Other(e.to_string()))?,
        );
        headers.insert(
            "X-Title",
            HeaderValue::from_str(&self.cfg.openrouter_app_name)
                .map_err(|e| AppError::Other(e.to_string()))?,
        );

        let mut body = json!({
            "model": model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
        });
        if json_object {
            body["response_format"] = json!({"type": "json_object"});
        }

        let client = self.client.clone();
        let url = OPENROUTER_URL;
        let resp = retry_http(
            || {
                let client = client.clone();
                let headers = headers.clone();
                let body = body.clone();
                async move {
                    client
                        .post(url)
                        .headers(headers)
                        .json(&body)
                        .send()
                        .await
                        .map_err(AppError::Http)
                }
            },
            4,
        )
        .await?;

        if !resp.status().is_success() {
            let t = resp.text().await.unwrap_or_default();
            return Err(AppError::Other(format!("OpenRouter HTTP error: {t}")));
        }

        let parsed: ChatCompletionResponse = resp.json().await.map_err(AppError::Http)?;
        let text = parsed
            .choices
            .first()
            .and_then(|c| c.message.content.clone())
            .unwrap_or_default();

        let (tin, tout) = parsed
            .usage
            .as_ref()
            .map(|u: &Usage| {
                (
                    u.prompt_tokens.unwrap_or(0),
                    u.completion_tokens.unwrap_or(0),
                )
            })
            .unwrap_or((0, 0));
        let cost = estimate_cost_usd(model, tin, tout);
        BudgetTracker::record_usage(pool, user_id, tin, tout, cost).await?;

        Ok(text)
    }

    /// Convenience: pick model from task kind.
    pub async fn chat_task(
        &self,
        user_id: i64,
        pool: &sqlx::SqlitePool,
        task: TaskKind,
        system: &str,
        user: &str,
        json_object: bool,
    ) -> AppResult<String> {
        let m = super::router::model_for(task, &self.cfg);
        self.chat(user_id, pool, &m, system, user, json_object).await
    }
}
