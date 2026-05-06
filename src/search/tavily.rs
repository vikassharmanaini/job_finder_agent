use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::metrics;

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub url: String,
    pub title: Option<String>,
    pub snippet: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TavilyResp {
    results: Option<Vec<TavilyResult>>,
}

#[derive(Debug, Deserialize)]
struct TavilyResult {
    url: String,
    title: Option<String>,
    content: Option<String>,
}

pub async fn tavily_search(
    client: &reqwest::Client,
    api_key: &str,
    query: &str,
) -> AppResult<Vec<SearchHit>> {
    metrics::SEARCH_REQUESTS_TOTAL.with_label_values(&["tavily"]).inc();
    let body = serde_json::json!({
        "api_key": api_key,
        "query": query,
        "search_depth": "basic",
        "max_results": 8,
    });
    let r = client
        .post("https://api.tavily.com/search")
        .json(&body)
        .send()
        .await?;
    if !r.status().is_success() {
        return Err(AppError::Other(format!("tavily {}", r.status())));
    }
    let json: TavilyResp = r.json().await?;
    Ok(json
        .results
        .unwrap_or_default()
        .into_iter()
        .map(|x| SearchHit {
            url: x.url,
            title: x.title,
            snippet: x.content,
        })
        .collect())
}
