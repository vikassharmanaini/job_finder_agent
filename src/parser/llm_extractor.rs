use crate::error::AppResult;
use crate::orchestrator::{job_extract_system, Orchestrator, TaskKind};
use crate::parser::schema::JobPosting;

pub async fn llm_extract_job(
    orch: &Orchestrator,
    pool: &sqlx::SqlitePool,
    user_id: i64,
    html_excerpt: &str,
) -> AppResult<JobPosting> {
    let system = job_extract_system();
    let excerpt: String = html_excerpt.chars().take(12_000).collect();
    let body = format!("HTML excerpt:\n{excerpt}");
    let json = orch
        .chat_task(
            user_id,
            pool,
            TaskKind::JobFallback,
            &system,
            &body,
            true,
        )
        .await?;
    let j: JobPosting = serde_json::from_str(&json)?;
    Ok(j)
}
