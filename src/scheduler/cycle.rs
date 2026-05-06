use chrono::{DateTime, Datelike, Duration as ChDur, Timelike, Utc};

use crate::app_state::AppState;
use crate::bot::{job_actions_keyboard, job_card_compact};
use crate::contacts;
use crate::error::{AppError, AppResult};
use crate::metrics;
use crate::orchestrator::{weekly_report_system, TaskKind};
use crate::parser::{self, JobPosting};
use crate::preferences::{tuning_from_json, UserPreferences};
use crate::rag::{blob_to_vec_f32, score_job, vec_f32_to_blob};
use crate::resume::ResumeProfile;
use crate::search::{build_queries, search_first_available, url_hash};

use sqlx::Row;
use teloxide::prelude::*;

fn user_due(last: Option<String>, interval: std::time::Duration, now: DateTime<Utc>) -> bool {
    let Some(ls) = last else {
        return true;
    };
    let Ok(prev) = DateTime::parse_from_rfc3339(&ls) else {
        return true;
    };
    let prev = prev.with_timezone(&Utc);
    let delta = now.signed_duration_since(prev);
    delta
        .to_std()
        .map(|d| d >= interval)
        .unwrap_or(true)
}

pub async fn tick_cycle(state: &AppState, bot: &Bot) -> AppResult<()> {
    let now = Utc::now();
    let rows = sqlx::query(
        "SELECT telegram_id, last_cycle_at, last_weekly_report_at, timezone FROM users WHERE is_active = 1 AND search_paused = 0",
    )
    .fetch_all(&state.pool)
    .await?;

    metrics::ACTIVE_USERS.set(rows.len() as i64);

    for row in rows {
        let user_id: i64 = row.try_get("telegram_id")?;
        let last_cycle: Option<String> = row.try_get("last_cycle_at").ok().flatten();
        if !user_due(last_cycle, state.cfg.search_interval, now) {
            continue;
        }
        if let Err(e) = run_user_cycle(state, bot, user_id).await {
            tracing::warn!("user {user_id} cycle: {e}");
            metrics::CYCLES_FAILED_TOTAL.inc();
        }
    }

    if state.cfg.weekly_report_enabled && now.weekday() == chrono::Weekday::Sun && now.hour() == 9 {
        let _ = maybe_weekly_reports(state, bot, now).await;
    }

    Ok(())
}

async fn maybe_weekly_reports(state: &AppState, bot: &Bot, now: DateTime<Utc>) -> AppResult<()> {
    let rows = sqlx::query(
        "SELECT telegram_id, last_weekly_report_at FROM users WHERE is_active = 1 AND search_paused = 0",
    )
    .fetch_all(&state.pool)
    .await?;
    for row in rows {
        let uid: i64 = row.try_get("telegram_id")?;
        let last_w: Option<String> = row.try_get("last_weekly_report_at").ok().flatten();
        if let Some(s) = last_w {
            if let Ok(t) = DateTime::parse_from_rfc3339(&s) {
                if now.signed_duration_since(t.with_timezone(&Utc)) < ChDur::days(6) {
                    continue;
                }
            }
        }
        if send_weekly_report(state, bot, uid).await.is_ok() {
            let ts = Utc::now().to_rfc3339();
            sqlx::query("UPDATE users SET last_weekly_report_at = ? WHERE telegram_id = ?")
                .bind(&ts)
                .bind(uid)
                .execute(&state.pool)
                .await?;
        }
    }
    Ok(())
}

async fn send_weekly_report(state: &AppState, bot: &Bot, user_id: i64) -> AppResult<()> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT profile_json FROM resume_profiles WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((prof_json,)) = row else {
        return Ok(());
    };
    let jobs: Vec<(String, String, f64)> = sqlx::query_as(
        "SELECT title, company, match_score FROM jobs WHERE user_id = ? ORDER BY fetched_at DESC LIMIT 20",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();
    let payload = serde_json::json!({
        "profile": serde_json::from_str::<serde_json::Value>(&prof_json).unwrap_or_default(),
        "recent_jobs": jobs.iter().map(|(t,c,s)| serde_json::json!({"title": t, "company": c, "score": s})).collect::<Vec<_>>(),
    })
    .to_string();
    let text = state
        .orchestrator
        .chat_task(
            user_id,
            &state.pool,
            TaskKind::WeeklyReport,
            &weekly_report_system(),
            &payload,
            false,
        )
        .await?;
    bot.send_message(ChatId(user_id), text)
        .await
        .map_err(|e| AppError::Telegram(e.to_string()))?;
    Ok(())
}

pub async fn run_user_cycle(state: &AppState, bot: &Bot, user_id: i64) -> AppResult<()> {
    let t0 = std::time::Instant::now();
    let row: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT profile_json, embedding FROM resume_profiles WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((profile_json, resume_blob)) = row else {
        return Ok(());
    };
    let profile: ResumeProfile = serde_json::from_str(&profile_json)?;
    let resume_emb = blob_to_vec_f32(Some(resume_blob.as_slice()));
    if resume_emb.is_empty() {
        return Ok(());
    }

    let mut prefs = load_preferences_row(&state.pool, user_id).await?;
    let tuning_raw: Option<String> = sqlx::query_scalar(
        "SELECT tuning_json FROM preferences WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    .ok()
    .flatten();
    let tun = tuning_from_json(tuning_raw);
    prefs.merge_tuning(&tun);

    let queries = build_queries(&profile, &prefs, 8);
    let max_llm = 5;
    let mut llm_used = 0u32;
    let mut searched: u32 = 0;
    let mut matched: u32 = 0;
    let mut digest_items: Vec<(i64, JobPosting, f32)> = vec![];

    for q in queries {
        let hits = search_first_available(&state.http, &state.cfg, &q).await.unwrap_or_default();
        metrics::JOBS_FOUND_TOTAL.inc_by(hits.len() as u64);
        searched = searched.saturating_add(hits.len() as u32);

        for h in hits {
            let hash = url_hash(&h.url);
            if prefs.skipped_url_hashes.contains(&hash) {
                continue;
            }
            let seen: Option<(i32,)> =
                sqlx::query_as("SELECT 1 FROM seen_jobs WHERE user_id = ? AND url_hash = ?")
                    .bind(user_id)
                    .bind(&hash)
                    .fetch_optional(&state.pool)
                    .await?;
            if seen.is_some() {
                continue;
            }

            sqlx::query("INSERT OR IGNORE INTO seen_jobs (user_id, url_hash, url) VALUES (?, ?, ?)")
                .bind(user_id)
                .bind(&hash)
                .bind(&h.url)
                .execute(&state.pool)
                .await?;

            let job =
                match parser::parse_job_url(state, user_id, &h.url, &mut llm_used, max_llm).await {
                    Ok(j) => j,
                    Err(e) => {
                        tracing::warn!("parse {}: {e}", h.url);
                        continue;
                    }
                };

            let embed_text = job.embedding_text();
            let job_emb = {
                let g = state.embedder.lock().await;
                match g.embed_passage(&embed_text) {
                    Ok(v) => v,
                    Err(e) => {
                        tracing::warn!("embed job: {e}");
                        continue;
                    }
                }
            };
            let score = score_job(&profile, &resume_emb, &job_emb, &job);
            if score < state.cfg.match_threshold {
                continue;
            }

            let skills_json = serde_json::to_string(&job.required_skills)?;
            let blob = vec_f32_to_blob(&job_emb);
            sqlx::query(
                r#"INSERT INTO jobs (user_id, url_hash, title, company, location, work_type, salary_text, description, skills_json, apply_url, posted_date, embedding, match_score)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                   ON CONFLICT(user_id, url_hash) DO UPDATE SET
                     title=excluded.title,
                     company=excluded.company,
                     description=excluded.description,
                     match_score=excluded.match_score,
                     embedding=excluded.embedding,
                     fetched_at=datetime('now')"#,
            )
            .bind(user_id)
            .bind(&hash)
            .bind(&job.title)
            .bind(&job.company)
            .bind(&job.location)
            .bind(&job.work_type)
            .bind(&job.salary_text)
            .bind(&job.description)
            .bind(&skills_json)
            .bind(&job.apply_url)
            .bind(&job.posted_date)
            .bind(&blob)
            .bind(score as f64)
            .execute(&state.pool)
            .await?;
            let jid: i64 = sqlx::query_scalar(
                "SELECT id FROM jobs WHERE user_id = ? AND url_hash = ?",
            )
            .bind(user_id)
            .bind(&hash)
            .fetch_one(&state.pool)
            .await?;
            matched += 1;
            digest_items.push((jid, job.clone(), score));

            if digest_items.len() <= 5 {
                let _ = contacts::enrich_job_contacts(state, user_id, jid, &job).await;
            }
        }
    }

    digest_items.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    digest_items.truncate(state.cfg.max_jobs_per_digest);

    let jobs_new = digest_items.len();
    let n_digest = jobs_new;
    for (jid, j, sc) in digest_items {
        let text = format!(
            "🎯 New match ({n_digest} in this run)\n{}",
            job_card_compact(jid, &j, sc)
        );
        let kb = job_actions_keyboard(jid, &j.apply_url);
        bot.send_message(ChatId(user_id), text)
            .reply_markup(kb)
            .await
            .map_err(|e| AppError::Telegram(e.to_string()))?;
    }

    let elapsed_ms = t0.elapsed().as_millis() as i32;
    sqlx::query("UPDATE users SET last_cycle_at = ? WHERE telegram_id = ?")
        .bind(Utc::now().to_rfc3339())
        .bind(user_id)
        .execute(&state.pool)
        .await?;

    sqlx::query(
        "INSERT INTO cycle_logs (user_id, jobs_searched, jobs_new, jobs_matched, tokens_spent, duration_ms)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(searched as i64)
    .bind(jobs_new as i64)
    .bind(matched as i64)
    .bind(0)
    .bind(elapsed_ms.max(1))
    .execute(&state.pool)
    .await?;

    Ok(())
}

async fn load_preferences_row(pool: &sqlx::SqlitePool, user_id: i64) -> AppResult<UserPreferences> {
    let row: Option<(String, String, String, String, Option<i64>, String)> = sqlx::query_as(
        "SELECT work_types, emp_types, locations, seniority, salary_min, blacklist FROM preferences WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    let Some((wt, et, loc, sen, sal, bl)) = row else {
        return Ok(UserPreferences::default());
    };
    Ok(UserPreferences {
        work_types: serde_json::from_str(&wt).unwrap_or_default(),
        emp_types: serde_json::from_str(&et).unwrap_or_default(),
        seniority: serde_json::from_str(&sen).unwrap_or_default(),
        locations: serde_json::from_str(&loc).unwrap_or_default(),
        salary_min: sal,
        blacklist: serde_json::from_str(&bl).unwrap_or_default(),
        skipped_url_hashes: vec![],
    })
}
