use crate::config::Config;
use crate::error::AppResult;

use super::bing::bing_search;
use super::brave::brave_search;
use super::serpapi::serpapi_search;
use super::tavily::{tavily_search, SearchHit};

pub async fn search_first_available(
    client: &reqwest::Client,
    cfg: &Config,
    query: &str,
) -> AppResult<Vec<SearchHit>> {
    if let Some(k) = &cfg.tavily_api_key {
        if let Ok(h) = tavily_search(client, k, query).await {
            if !h.is_empty() {
                return Ok(h);
            }
        }
    }
    if let Some(k) = &cfg.brave_api_key {
        if let Ok(h) = brave_search(client, k, query).await {
            if !h.is_empty() {
                return Ok(h);
            }
        }
    }
    if let Some(k) = &cfg.serpapi_api_key {
        if let Ok(h) = serpapi_search(client, k, query).await {
            if !h.is_empty() {
                return Ok(h);
            }
        }
    }
    if let Some(k) = &cfg.bing_search_api_key {
        return bing_search(client, k, query).await;
    }
    Ok(vec![])
}
