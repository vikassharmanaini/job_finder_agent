mod formatter;
mod state;

pub use formatter::{contacts_text, job_actions_keyboard, job_card_compact};
pub use state::DialogueState;

use std::sync::Arc;

use teloxide::{
    dispatching::dialogue::{Dialogue, InMemStorage},
    net::Download,
    prelude::*,
    types::{CallbackQuery, InlineKeyboardButton, InlineKeyboardMarkup, ParseMode},
    utils::command::BotCommands,
};

use crate::app_state::AppState;
use crate::preferences::{apply_toggle, preferences_keyboard, UserPreferences};
use crate::rag::vec_f32_to_blob;
use crate::resume::{analyze_resume_text, extract_bytes, ResumeProfile};
use crate::scheduler::run_user_cycle;

type MyDialogue = Dialogue<DialogueState, InMemStorage<DialogueState>>;
type HandlerResult = anyhow::Result<()>;

#[derive(BotCommands, Clone, Debug)]
#[command(rename_rule = "lowercase", description = "Job Finder Agent:")]
enum Command {
    #[command(description = "Help")]
    Help,
    #[command(description = "Register / welcome")]
    Start,
    #[command(description = "Upload resume PDF/DOCX")]
    Resume,
    #[command(description = "Preferences")]
    Preferences,
    #[command(description = "Run search now")]
    Jobs,
    #[command(description = "Status")]
    Status,
    #[command(description = "Pause scheduler")]
    Pause,
    #[command(description = "Resume scheduler")]
    ResumeSearch,
}

pub async fn run_bot(bot: Bot, state: Arc<AppState>) {
    let storage = InMemStorage::<DialogueState>::new();

    let cmd = dptree::entry()
        .filter_command::<Command>()
        .branch(dptree::case![Command::Start].endpoint(start))
        .branch(dptree::case![Command::Help].endpoint(help))
        .branch(dptree::case![Command::Resume].endpoint(resume_cmd))
        .branch(dptree::case![Command::Preferences].endpoint(prefs_cmd))
        .branch(dptree::case![Command::Jobs].endpoint(jobs_cmd))
        .branch(dptree::case![Command::Status].endpoint(status_cmd))
        .branch(dptree::case![Command::Pause].endpoint(pause_cmd))
        .branch(dptree::case![Command::ResumeSearch].endpoint(resume_search_cmd));

    let dlg = Update::filter_message()
        .enter_dialogue::<Message, InMemStorage<DialogueState>, DialogueState>()
        .branch(
            dptree::case![DialogueState::AwaitingResume].endpoint(recv_resume),
        )
        .branch(
            dptree::case![DialogueState::AwaitingLocations].endpoint(recv_locations),
        );

    let handler = dptree::entry()
        .branch(Update::filter_callback_query().endpoint(callback_handler))
        .branch(
            Update::filter_message()
                .branch(cmd)
                .branch(dlg),
        );

    Dispatcher::builder(bot.clone(), handler)
        .dependencies(dptree::deps![storage, state])
        .enable_ctrlc_handler()
        .build()
        .dispatch()
        .await;
}

async fn start(bot: Bot, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    sqlx::query("INSERT OR IGNORE INTO users (telegram_id) VALUES (?)")
        .bind(uid)
        .execute(&state.pool)
        .await?;
    bot.send_message(
        msg.chat.id,
        "Welcome! /resume → upload PDF/DOCX, then /preferences.",
    )
    .await?;
    Ok(())
}

async fn help(bot: Bot, msg: Message) -> HandlerResult {
    bot.send_message(msg.chat.id, Command::descriptions().to_string())
        .await?;
    Ok(())
}

async fn resume_cmd(bot: Bot, dialogue: MyDialogue, msg: Message) -> HandlerResult {
    dialogue.update(DialogueState::AwaitingResume).await?;
    bot.send_message(msg.chat.id, "Send your resume as PDF or DOCX.")
        .await?;
    Ok(())
}

async fn recv_resume(bot: Bot, dialogue: MyDialogue, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    let Some(doc) = msg.document() else {
        bot.send_message(msg.chat.id, "Upload a PDF or DOCX.").await?;
        return Ok(());
    };
    let fname = doc.file_name.clone().unwrap_or_else(|| "resume.pdf".into());
    let file = bot.get_file(&doc.file.id).await?;
    let mut buf = Vec::new();
    bot.download_file(&file.path, &mut buf).await?;
    let text = match extract_bytes(&fname, &buf) {
        Ok(t) => t,
        Err(e) => {
            bot.send_message(msg.chat.id, format!("Extract error: {e}")).await?;
            return Ok(());
        }
    };
    bot.send_message(msg.chat.id, "Analyzing…").await?;
    let profile = match analyze_resume_text(&state.orchestrator, &state.pool, uid, &text).await {
        Ok(p) => p,
        Err(e) => {
            bot.send_message(msg.chat.id, format!("Analysis failed: {e}")).await?;
            return Ok(());
        }
    };
    let pj = serde_json::to_string(&profile)?;
    sqlx::query(
        "INSERT INTO pending_resume (user_id, profile_json, raw_text) VALUES (?, ?, ?)
         ON CONFLICT(user_id) DO UPDATE SET profile_json=excluded.profile_json, raw_text=excluded.raw_text, updated_at=datetime('now')",
    )
    .bind(uid)
    .bind(&pj)
    .bind(&text)
    .execute(&state.pool)
    .await?;

    let title = profile
        .job_titles_fit
        .first()
        .map(String::as_str)
        .unwrap_or(&profile.seniority);
    let card = format!(
        "I see <b>{}</b> ({:.1} yoe). {}\n\nLook right?",
        teloxide::utils::html::escape(title),
        profile.years_of_experience,
        teloxide::utils::html::escape(&profile.summary)
    );
    let kb = InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::callback("Yes", "pr:yes"),
        InlineKeyboardButton::callback("Re-upload", "pr:no"),
    ]]);
    bot.send_message(msg.chat.id, card)
        .parse_mode(ParseMode::Html)
        .reply_markup(kb)
        .await?;
    dialogue.update(DialogueState::Idle).await?;
    Ok(())
}

async fn prefs_cmd(bot: Bot, dialogue: MyDialogue, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    sqlx::query("INSERT OR IGNORE INTO users (telegram_id) VALUES (?)")
        .bind(uid)
        .execute(&state.pool)
        .await?;
    let p = load_prefs_db(&state.pool, uid).await.unwrap_or_default();
    dialogue.update(DialogueState::AwaitingLocations).await?;
    bot.send_message(
        msg.chat.id,
        "Toggle options, tap Done, then send locations (comma-separated) or \"worldwide\".",
    )
    .reply_markup(preferences_keyboard(&p))
    .await?;
    Ok(())
}

async fn recv_locations(bot: Bot, dialogue: MyDialogue, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    let Some(txt) = msg.text() else {
        return Ok(());
    };
    let mut p = load_prefs_db(&state.pool, uid).await.unwrap_or_default();
    p.locations = txt
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    save_prefs_db(&state.pool, uid, &p).await?;
    bot.send_message(msg.chat.id, "Preferences saved. /jobs to search now.")
        .await?;
    dialogue.update(DialogueState::Idle).await?;
    Ok(())
}

async fn jobs_cmd(bot: Bot, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    bot.send_message(msg.chat.id, "Running cycle…").await?;
    if let Err(e) = run_user_cycle(&state, &bot, uid).await {
        bot.send_message(msg.chat.id, format!("Error: {e}")).await?;
    }
    Ok(())
}

async fn status_cmd(bot: Bot, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let row: Option<(i32, Option<String>)> = sqlx::query_as(
        "SELECT search_paused, last_cycle_at FROM users WHERE telegram_id = ?",
    )
    .bind(uid)
    .fetch_optional(&state.pool)
    .await?;
    let tok: Option<(i64, i64, f64)> = sqlx::query_as(
        "SELECT tokens_in, tokens_out, cost_usd FROM token_usage WHERE user_id = ? AND date = ?",
    )
    .bind(uid)
    .bind(&today)
    .fetch_optional(&state.pool)
    .await?;
    let (ti, to, cst) = tok.unwrap_or((0, 0, 0.0));
    let (sp, last) = row.unwrap_or((0, None));
    bot.send_message(
        msg.chat.id,
        format!(
            "Paused: {}\nLast cycle: {:?}\nToday tokens in/out: {}/{} (${:.4})\nDaily budget: ${:.2}",
            sp != 0,
            last,
            ti,
            to,
            cst,
            state.cfg.daily_token_budget_usd
        ),
    )
    .await?;
    Ok(())
}

async fn pause_cmd(bot: Bot, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    sqlx::query("UPDATE users SET search_paused = 1 WHERE telegram_id = ?")
        .bind(uid)
        .execute(&state.pool)
        .await?;
    bot.send_message(msg.chat.id, "Paused.").await?;
    Ok(())
}

async fn resume_search_cmd(bot: Bot, msg: Message, state: Arc<AppState>) -> HandlerResult {
    let uid = msg.chat.id.0;
    sqlx::query("UPDATE users SET search_paused = 0 WHERE telegram_id = ?")
        .bind(uid)
        .execute(&state.pool)
        .await?;
    bot.send_message(msg.chat.id, "Scheduler resumed.").await?;
    Ok(())
}

async fn callback_handler(bot: Bot, q: CallbackQuery, state: Arc<AppState>) -> HandlerResult {
    let Some(data) = q.data.clone() else {
        return Ok(());
    };
    let Some(m) = &q.message else {
        return Ok(());
    };
    let chat_id = m.chat.id;
    let uid = q.from.id.0 as i64;

    if data.starts_with("pf:") {
        let mut p = load_prefs_db(&state.pool, uid).await.unwrap_or_default();
        if data == "pf:done" {
            save_prefs_db(&state.pool, uid, &p).await?;
            bot.send_message(
                chat_id,
                "Toggles saved. Send locations (comma-separated) or \"worldwide\".",
            )
            .await?;
        } else {
            let parts: Vec<&str> = data.split(':').collect();
            if parts.len() == 3 {
                apply_toggle(&mut p, parts[1], parts[2]);
            }
            bot.edit_message_reply_markup(chat_id, m.id)
                .reply_markup(preferences_keyboard(&p))
                .await
                .ok();
        }
        return Ok(());
    }

    if data == "pr:yes" {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT profile_json, raw_text FROM pending_resume WHERE user_id = ?",
        )
        .bind(uid)
        .fetch_optional(&state.pool)
        .await?;
        if let Some((pj, raw)) = row {
            let profile: ResumeProfile = serde_json::from_str(&pj)?;
            let emb = {
                let g = state.embedder.lock().await;
                g.embed_passage(&profile.embedding_text())?
            };
            let blob = vec_f32_to_blob(&emb);
            sqlx::query(
                r#"INSERT INTO resume_profiles (user_id, raw_text, profile_json, embedding, updated_at)
                   VALUES (?, ?, ?, ?, datetime('now'))
                   ON CONFLICT(user_id) DO UPDATE SET
                     raw_text=excluded.raw_text,
                     profile_json=excluded.profile_json,
                     embedding=excluded.embedding,
                     updated_at=excluded.updated_at"#,
            )
            .bind(uid)
            .bind(raw)
            .bind(&pj)
            .bind(&blob)
            .execute(&state.pool)
            .await?;
            sqlx::query("DELETE FROM pending_resume WHERE user_id = ?")
                .bind(uid)
                .execute(&state.pool)
                .await?;
            bot.send_message(chat_id, "Profile saved. /preferences next.")
                .await?;
        }
        return Ok(());
    }
    if data == "pr:no" {
        bot.send_message(chat_id, "Send another file via /resume.")
            .await?;
        return Ok(());
    }

    if let Some(rest) = data.strip_prefix("jb:sk:") {
        if let Ok(jid) = rest.parse::<i64>() {
            if let Some((h,)) = sqlx::query_as::<_, (String,)>(
                "SELECT url_hash FROM jobs WHERE id = ? AND user_id = ?",
            )
            .bind(jid)
            .bind(uid)
            .fetch_optional(&state.pool)
            .await?
            {
                skip_job(&state.pool, uid, &h).await.ok();
            }
        }
        bot.send_message(chat_id, "Skip saved.")
            .await?;
        return Ok(());
    }

    if let Some(rest) = data.strip_prefix("jb:co:") {
        if let Ok(jid) = rest.parse::<i64>() {
            let rows: Vec<(String, String, Option<String>, Option<String>, Option<String>)> =
                sqlx::query_as(
                    "SELECT name, title, linkedin_url, email, synthesis FROM contacts WHERE job_id = ?",
                )
                .bind(jid)
                .fetch_all(&state.pool)
                .await
                .unwrap_or_default();
            let t = contacts_text(&rows);
            bot.send_message(chat_id, t)
                .parse_mode(ParseMode::Html)
                .await?;
        }
        return Ok(());
    }

    Ok(())
}

async fn skip_job(pool: &sqlx::SqlitePool, uid: i64, hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT OR IGNORE INTO preferences (user_id) VALUES (?)")
        .bind(uid)
        .execute(pool)
        .await?;
    let tun: Option<String> =
        sqlx::query_scalar("SELECT tuning_json FROM preferences WHERE user_id = ?")
            .bind(uid)
            .fetch_optional(pool)
            .await?;
    let mut t = crate::preferences::tuning_from_json(tun);
    if !t.skipped_url_hashes.contains(&hash.to_string()) {
        t.skipped_url_hashes.push(hash.to_string());
    }
    let tj = serde_json::to_string(&t).unwrap_or_else(|_| "{}".into());
    sqlx::query("UPDATE preferences SET tuning_json = ? WHERE user_id = ?")
        .bind(tj)
        .bind(uid)
        .execute(pool)
        .await?;
    Ok(())
}

async fn load_prefs_db(pool: &sqlx::SqlitePool, uid: i64) -> Result<UserPreferences, sqlx::Error> {
    let row: Option<(String, String, String, String, Option<i64>, String)> = sqlx::query_as(
        "SELECT work_types, emp_types, locations, seniority, salary_min, blacklist FROM preferences WHERE user_id = ?",
    )
    .bind(uid)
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

async fn save_prefs_db(pool: &sqlx::SqlitePool, uid: i64, p: &UserPreferences) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO preferences (user_id, work_types, emp_types, locations, seniority, salary_min, blacklist, updated_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, datetime('now'))
           ON CONFLICT(user_id) DO UPDATE SET
             work_types=excluded.work_types,
             emp_types=excluded.emp_types,
             locations=excluded.locations,
             seniority=excluded.seniority,
             salary_min=excluded.salary_min,
             blacklist=excluded.blacklist,
             updated_at=excluded.updated_at"#,
    )
    .bind(uid)
    .bind(serde_json::to_string(&p.work_types).unwrap_or_else(|_| "[]".into()))
    .bind(serde_json::to_string(&p.emp_types).unwrap_or_else(|_| "[]".into()))
    .bind(serde_json::to_string(&p.locations).unwrap_or_else(|_| "[]".into()))
    .bind(serde_json::to_string(&p.seniority).unwrap_or_else(|_| "[]".into()))
    .bind(p.salary_min)
    .bind(serde_json::to_string(&p.blacklist).unwrap_or_else(|_| "[]".into()))
    .execute(pool)
    .await?;
    Ok(())
}
