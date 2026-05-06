use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy)]
pub enum TaskKind {
    ResumeParse,
    JobFallback,
    ContactSynth,
    MatchExplain,
    WeeklyReport,
    QueryGen,
}

pub fn model_for(task: TaskKind, cfg: &crate::config::Config) -> String {
    match task {
        TaskKind::ResumeParse => cfg.model_resume_parse.clone(),
        TaskKind::JobFallback => cfg.model_job_fallback.clone(),
        TaskKind::ContactSynth => cfg.model_contact_synth.clone(),
        TaskKind::MatchExplain => cfg.model_match_explain.clone(),
        TaskKind::WeeklyReport => cfg.model_weekly_report.clone(),
        TaskKind::QueryGen => cfg.model_resume_parse.clone(),
    }
}

#[derive(Debug, Deserialize)]
pub struct ChatCompletionResponse {
    pub choices: Vec<Choice>,
    pub usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
pub struct Choice {
    pub message: MessageBody,
}

#[derive(Debug, Deserialize)]
pub struct MessageBody {
    pub content: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Usage {
    pub prompt_tokens: Option<u32>,
    pub completion_tokens: Option<u32>,
    pub total_tokens: Option<u32>,
}
