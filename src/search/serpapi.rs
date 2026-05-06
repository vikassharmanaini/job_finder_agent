use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::metrics;

use super::tavily::SearchHit;

#[derive(Debug, Deserialize)]
struct SerpJson {
    organic_results: Option<Vec<SerpOrganic>>,
}

#[derive(Debug, Deserialize)]
struct SerpOrganic {
    link: String,
    title: Option<String>,
    snippet: Option<String>,
}

pub async fn serpapi_search(
    client: &reqwest::Client,
    api_key: &str,
    query: &str,
) -> AppResult<Vec<SearchHit>> {
    metrics::SEARCH_REQUESTS_TOTAL
        .with_label_values(&["serpapi"])
        .inc();
    let url = format!(
        "https://serpapi.com/search.json?q={}&api_key={}&engine=google",
        urlencoding::encode(query),
        urlencoding::encode(api_key)
    );
    let r = client.get(&url).send().await?;
    if !r.status().is_success() {
        return Err(AppError::Other(format!("serpapi {}", r.status())));
    }
    let json: SerpJson = r.json().await?;
    Ok(json
        .organic_results
        .unwrap_or_default()
        .into_iter()
        .map(|x| SearchHit {
            url: x.link,
            title: x.title,
            snippet: x.snippet,
        })
        .collect())
}
