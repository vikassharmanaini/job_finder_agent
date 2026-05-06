use crate::error::{AppError, AppResult};
use crate::orchestrator::retry_http;

pub async fn fetch_html(client: &reqwest::Client, url: &str) -> AppResult<String> {
    let url = url.to_string();
    let client = client.clone();
    let txt = retry_http(
        || {
            let client = client.clone();
            let url = url.clone();
            async move {
                let r = client.get(&url).send().await.map_err(AppError::Http)?;
                if !r.status().is_success() {
                    return Err(AppError::Other(format!("fetch {}", r.status())));
                }
                r.text().await.map_err(AppError::Http)
            }
        },
        3,
    )
    .await?;
    Ok(txt)
}
