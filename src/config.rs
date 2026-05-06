use std::env;
use std::time::Duration;

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct Config {
    pub telegram_bot_token: String,
    pub openrouter_api_key: String,
    pub openrouter_http_referer: String,
    pub openrouter_app_name: String,
    pub database_url: String,
    pub tavily_api_key: Option<String>,
    pub brave_api_key: Option<String>,
    pub serpapi_api_key: Option<String>,
    pub bing_search_api_key: Option<String>,
    pub hunter_io_api_key: Option<String>,
    pub daily_token_budget_usd: f64,
    pub search_interval: Duration,
    pub match_threshold: f32,
    pub max_jobs_per_digest: usize,
    pub max_llm_job_parse_ratio: f32,
    pub metrics_bind: String,
    pub weekly_report_enabled: bool,
    pub weekly_report_cron: String,
    pub model_resume_parse: String,
    pub model_job_fallback: String,
    pub model_contact_synth: String,
    pub model_match_explain: String,
    pub model_weekly_report: String,
}

impl Config {
    pub fn from_env() -> Result<Self, AppError> {
        dotenvy::dotenv().ok();
        let telegram_bot_token = env_var("TELEGRAM_BOT_TOKEN")?;
        let openrouter_api_key = env_var("OPENROUTER_API_KEY")?;
        let openrouter_http_referer = env::var("OPENROUTER_HTTP_REFERER")
            .unwrap_or_else(|_| "https://localhost".into());
        let openrouter_app_name = env::var("OPENROUTER_APP_NAME").unwrap_or_else(|_| "job-finder".into());
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| AppError::Config("DATABASE_URL required".into()))?;

        let tavily_api_key = optional_env("TAVILY_API_KEY");
        let brave_api_key = optional_env("BRAVE_API_KEY");
        let serpapi_api_key = optional_env("SERPAPI_API_KEY");
        let bing_search_api_key = optional_env("BING_SEARCH_API_KEY");

        if tavily_api_key.is_none()
            && brave_api_key.is_none()
            && serpapi_api_key.is_none()
            && bing_search_api_key.is_none()
        {
            return Err(AppError::Config(
                "At least one search API key required (TAVILY, BRAVE, SERPAPI, BING)".into(),
            ));
        }

        let hunter_io_api_key = optional_env("HUNTER_IO_API_KEY");

        let daily_token_budget_usd: f64 = env::var("DAILY_TOKEN_BUDGET_USD")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.10);

        let search_interval_hours: u64 = env::var("SEARCH_INTERVAL_HOURS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(24);
        let search_interval = Duration::from_secs(search_interval_hours * 3600);

        let match_threshold: f32 = env::var("MATCH_THRESHOLD")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.65);

        let max_jobs_per_digest: usize = env::var("MAX_JOBS_PER_DIGEST")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10);

        let max_llm_job_parse_ratio: f32 = env::var("MAX_LLM_JOB_PARSE_RATIO")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.2);

        let metrics_bind = env::var("METRICS_BIND").unwrap_or_else(|_| "127.0.0.1:9898".into());

        let weekly_report_enabled = env::var("WEEKLY_REPORT_ENABLED")
            .ok()
            .map(|s| s == "1" || s.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        let weekly_report_cron =
            env::var("WEEKLY_REPORT_CRON").unwrap_or_else(|_| "0 9 * * SUN".into());

        Ok(Config {
            telegram_bot_token,
            openrouter_api_key,
            openrouter_http_referer,
            openrouter_app_name,
            database_url,
            tavily_api_key,
            brave_api_key,
            serpapi_api_key,
            bing_search_api_key,
            hunter_io_api_key,
            daily_token_budget_usd,
            search_interval,
            match_threshold,
            max_jobs_per_digest,
            max_llm_job_parse_ratio,
            metrics_bind,
            weekly_report_enabled,
            weekly_report_cron,
            model_resume_parse: env::var("MODEL_RESUME_PARSE")
                .unwrap_or_else(|_| "meta-llama/llama-3.1-8b-instruct".into()),
            model_job_fallback: env::var("MODEL_JOB_FALLBACK")
                .unwrap_or_else(|_| "mistralai/mistral-7b-instruct".into()),
            model_contact_synth: env::var("MODEL_CONTACT_SYNTH")
                .unwrap_or_else(|_| "anthropic/claude-haiku-4-5".into()),
            model_match_explain: env::var("MODEL_MATCH_EXPLAIN")
                .unwrap_or_else(|_| "anthropic/claude-haiku-4-5".into()),
            model_weekly_report: env::var("MODEL_WEEKLY_REPORT")
                .unwrap_or_else(|_| "anthropic/claude-sonnet-4-20250514".into()),
        })
    }
}

fn env_var(name: &'static str) -> Result<String, AppError> {
    env::var(name).map_err(|_| AppError::Config(format!("{name} required")))
}

fn optional_env(name: &'static str) -> Option<String> {
    env::var(name).ok().filter(|s| !s.trim().is_empty())
}
