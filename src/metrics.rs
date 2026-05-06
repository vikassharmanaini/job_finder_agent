use axum::{routing::get, Router};
use lazy_static::lazy_static;
use prometheus::{Encoder, IntCounter, IntCounterVec, IntGauge, Opts, TextEncoder};

lazy_static! {
    pub static ref JOBS_FOUND_TOTAL: IntCounter =
        IntCounter::with_opts(Opts::new("jobs_found_total", "Job URLs discovered")).unwrap();
    pub static ref TOKENS_SPENT_TOTAL: IntCounter =
        IntCounter::with_opts(Opts::new("tokens_spent_total", "LLM tokens in+out")).unwrap();
    pub static ref SEARCH_REQUESTS_TOTAL: IntCounterVec = IntCounterVec::new(
        prometheus::Opts::new("search_requests_total", "Search HTTP calls"),
        &["provider"]
    )
    .unwrap();
    pub static ref CYCLES_FAILED_TOTAL: IntCounter =
        IntCounter::with_opts(Opts::new("cycles_failed_total", "Failed scheduler cycles")).unwrap();
    pub static ref ACTIVE_USERS: IntGauge =
        IntGauge::with_opts(Opts::new("active_users", "Active users gauge")).unwrap();
}

pub fn register_defaults() {
    prometheus::default_registry()
        .register(Box::new(JOBS_FOUND_TOTAL.clone()))
        .ok();
    prometheus::default_registry()
        .register(Box::new(TOKENS_SPENT_TOTAL.clone()))
        .ok();
    prometheus::default_registry()
        .register(Box::new(SEARCH_REQUESTS_TOTAL.clone()))
        .ok();
    prometheus::default_registry()
        .register(Box::new(CYCLES_FAILED_TOTAL.clone()))
        .ok();
    prometheus::default_registry()
        .register(Box::new(ACTIVE_USERS.clone()))
        .ok();
}

pub fn app() -> Router {
    Router::new().route("/metrics", get(metrics_handler))
}

async fn metrics_handler() -> (axum::http::StatusCode, String) {
    let encoder = TextEncoder::new();
    let metric_families = prometheus::gather();
    let mut buf = Vec::new();
    if encoder.encode(&metric_families, &mut buf).is_err() {
        return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "encode failed".into(),
        );
    }
    let s = String::from_utf8_lossy(&buf).into_owned();
    (axum::http::StatusCode::OK, s)
}

pub async fn serve(bind: &str) -> Result<(), std::io::Error> {
    register_defaults();
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("metrics listening on http://{bind}/metrics");
    axum::serve(listener, app().into_make_service()).await
}
