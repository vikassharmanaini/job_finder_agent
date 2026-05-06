use serde_json::json;
use url::Url;

use crate::app_state::AppState;
use crate::error::AppResult;
use crate::orchestrator::{contact_rank_system, TaskKind};
use crate::parser::JobPosting;
use crate::search::{search_first_available, SearchHit};

pub async fn enrich_job_contacts(
    state: &AppState,
    user_id: i64,
    job_id: i64,
    job: &JobPosting,
) -> AppResult<()> {
    let mut company = job.company.clone();
    if company.is_empty() {
        company = domain_from_job(job).unwrap_or_default();
    }
    if company.is_empty() {
        return Ok(());
    }

    let mut hits: Vec<SearchHit> = Vec::new();
    let q1 = format!(
        "site:linkedin.com/in \"{company}\" (recruiter OR talent OR hiring)"
    );
    if let Ok(mut h) = search_first_available(&state.http, &state.cfg, &q1).await {
        hits.append(&mut h);
    }
    let q2 = format!("site:linkedin.com/in \"{company}\" engineering manager");
    if let Ok(mut h) = search_first_available(&state.http, &state.cfg, &q2).await {
        hits.append(&mut h);
    }

    if let (Some(key), Some(domain)) = (&state.cfg.hunter_io_api_key, domain_from_job(job)) {
        if let Ok(emails) = hunter_domain_search(&state.http, key, &domain).await {
            for e in emails {
                sqlx::query(
                    "INSERT INTO contacts (job_id, name, title, linkedin_url, email, twitter, relevance, synthesis)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(job_id)
                .bind("")
                .bind("Email")
                .bind("")
                .bind(&e)
                .bind("")
                .bind(0.5_f64)
                .bind("from Hunter.io")
                .execute(&state.pool)
                .await
                .ok();
            }
        }
    }

    let synth_input = json!({
        "job_title": job.title,
        "company": company,
        "candidates": hits.iter().take(8).map(|h| {
            json!({"title": h.title, "url": h.url, "snippet": h.snippet})
        }).collect::<Vec<_>>(),
    })
    .to_string();

    let content = match state
        .orchestrator
        .chat_task(
            user_id,
            &state.pool,
            TaskKind::ContactSynth,
            &contact_rank_system(),
            &synth_input,
            false,
        )
        .await
    {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("contact synth failed: {e}");
            String::new()
        }
    };

    if let Ok(rows) = serde_json::from_str::<Vec<serde_json::Value>>(&content) {
        for row in rows.into_iter().take(5) {
            let name = row.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let title = row.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let li = row
                .get("linkedin_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let email = row.get("email").and_then(|v| v.as_str()).unwrap_or("");
            let twitter = row.get("twitter").and_then(|v| v.as_str()).unwrap_or("");
            let rel = row.get("relevance").and_then(|v| v.as_f64()).unwrap_or(0.5);
            let tip = row.get("tip").and_then(|v| v.as_str()).unwrap_or("");
            sqlx::query(
                "INSERT INTO contacts (job_id, name, title, linkedin_url, email, twitter, relevance, synthesis)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(job_id)
            .bind(name)
            .bind(title)
            .bind(li)
            .bind(email)
            .bind(twitter)
            .bind(rel)
            .bind(tip)
            .execute(&state.pool)
            .await?;
        }
    } else {
        for h in hits.into_iter().take(3) {
            sqlx::query(
                "INSERT INTO contacts (job_id, name, title, linkedin_url, email, twitter, relevance, synthesis)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(job_id)
            .bind(h.title.unwrap_or_default())
            .bind("Search hit")
            .bind(&h.url)
            .bind("")
            .bind("")
            .bind(0.3_f64)
            .bind(h.snippet.unwrap_or_default())
            .execute(&state.pool)
            .await?;
        }
    }

    Ok(())
}

fn domain_from_job(job: &JobPosting) -> Option<String> {
    let u = Url::parse(job.apply_url.as_str()).ok()?;
    u.host_str().map(|h| h.trim_start_matches("www.").to_string())
}

#[derive(serde::Deserialize)]
struct HunterResp {
    data: Option<HunterData>,
}

#[derive(serde::Deserialize)]
struct HunterData {
    emails: Option<Vec<HunterEmail>>,
}

#[derive(serde::Deserialize)]
struct HunterEmail {
    value: Option<String>,
}

async fn hunter_domain_search(
    client: &reqwest::Client,
    key: &str,
    domain: &str,
) -> AppResult<Vec<String>> {
    let url = format!(
        "https://api.hunter.io/v2/domain-search?domain={}&api_key={}",
        urlencoding::encode(domain),
        urlencoding::encode(key)
    );
    let r = client.get(&url).send().await?;
    if !r.status().is_success() {
        return Ok(vec![]);
    }
    let j: HunterResp = r.json().await.unwrap_or(HunterResp { data: None });
    Ok(j.data
        .and_then(|d| d.emails)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| e.value)
        .take(5)
        .collect())
}
