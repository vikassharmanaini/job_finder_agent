use crate::error::AppResult;
use crate::orchestrator::{
    compress_resume_text, resume_parse_system, resume_schema_json, Orchestrator, TaskKind,
};

use super::types::ResumeProfile;

pub async fn analyze_resume_text(
    orch: &Orchestrator,
    pool: &sqlx::SqlitePool,
    user_id: i64,
    raw: &str,
) -> AppResult<ResumeProfile> {
    let system = resume_parse_system(resume_schema_json());
    let user = compress_resume_text(raw);
    let json = orch
        .chat_task(user_id, pool, TaskKind::ResumeParse, &system, &user, true)
        .await?;
    let p: ResumeProfile = serde_json::from_str(&json)?;
    Ok(p)
}
