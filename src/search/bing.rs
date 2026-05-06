use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::metrics;

use super::tavily::SearchHit;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BingResp {
    web_pages: Option<BingWeb>,
}

#[derive(Debug, Deserialize)]
struct BingWeb {
    value: Option<Vec<BingValue>>,
}

#[derive(Debug, Deserialize)]
struct BingValue {
    url: String,
    name: Option<String>,
    snippet: Option<String>,
}

pub async fn bing_search(
    client: &reqwest::Client,
    api_key: &str,
    query: &str,
) -> AppResult<Vec<SearchHit>> {
    metrics::SEARCH_REQUESTS_TOTAL.with_label_values(&["bing"]).inc();
    let url = format!(
        "https://api.bing.microsoft.com/v7.0/search?q={}",
        urlencoding::encode(query)
    );
    let r = client
        .get(&url)
        .header("Ocp-Apim-Subscription-Key", api_key)
        .send()
        .await?;
    if !r.status().is_success() {
        return Err(AppError::Other(format!("bing {}", r.status())));
    }
    let json: BingResp = r.json().await?;
    Ok(json
        .web_pages
        .and_then(|w| w.value)
        .unwrap_or_default()
        .into_iter()
        .map(|x| SearchHit {
            url: x.url,
            title: x.name,
            snippet: x.snippet,
        })
        .collect())
}
