use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::metrics;

use super::tavily::SearchHit;

#[derive(Debug, Deserialize)]
struct BraveWeb {
    web: Option<BraveResults>,
}

#[derive(Debug, Deserialize)]
struct BraveResults {
    results: Option<Vec<BraveItem>>,
}

#[derive(Debug, Deserialize)]
struct BraveItem {
    url: String,
    title: Option<String>,
    description: Option<String>,
}

pub async fn brave_search(
    client: &reqwest::Client,
    api_key: &str,
    query: &str,
) -> AppResult<Vec<SearchHit>> {
    metrics::SEARCH_REQUESTS_TOTAL.with_label_values(&["brave"]).inc();
    let url = format!(
        "https://api.search.brave.com/res/v1/web/search?q={}",
        urlencoding::encode(query)
    );
    let r = client
        .get(&url)
        .header("X-Subscription-Token", api_key)
        .send()
        .await?;
    if !r.status().is_success() {
        return Err(AppError::Other(format!("brave {}", r.status())));
    }
    let json: BraveWeb = r.json().await?;
    Ok(json
        .web
        .and_then(|w| w.results)
        .unwrap_or_default()
        .into_iter()
        .map(|x| SearchHit {
            url: x.url,
            title: x.title,
            snippet: x.description,
        })
        .collect())
}
