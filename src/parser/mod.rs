mod fetcher;
mod llm_extractor;
mod schema;
mod structured;

pub use fetcher::fetch_html;
pub use llm_extractor::llm_extract_job;
pub use schema::JobPosting;
pub use structured::{parse_greenhouse_json, try_structured};

use crate::app_state::AppState;
use crate::error::AppResult;

/// Fetch URL and return structured job; may use LLM if structured parse is thin.
pub async fn parse_job_url(
    state: &AppState,
    user_id: i64,
    url: &str,
    llm_budget_count: &mut u32,
    llm_budget_max: u32,
) -> AppResult<JobPosting> {
    let html = fetch_html(&state.http, url).await?;
    let mut job = try_structured(&html, url).unwrap_or_else(|| JobPosting {
        apply_url: url.into(),
        description: String::new(),
        ..Default::default()
    });

    let needs_llm = job.title.is_empty() || job.description.len() < 80;
    if needs_llm && *llm_budget_count < llm_budget_max {
        *llm_budget_count += 1;
        job = llm_extract_job(&state.orchestrator, &state.pool, user_id, &html).await?;
        if job.apply_url.is_empty() {
            job.apply_url = url.into();
        }
    }

    Ok(job)
}
