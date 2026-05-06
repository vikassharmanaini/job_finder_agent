use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup};

use crate::parser::JobPosting;

pub fn job_card_compact(_job_id: i64, j: &JobPosting, score: f32) -> String {
    format!(
        "🏢 <b>{}</b> @ {}\n💼 {} · {}\n💰 {}\n⭐ {:.0}% match\n🔗 {}",
        teloxide::utils::html::escape(&j.title),
        teloxide::utils::html::escape(&j.company),
        teloxide::utils::html::escape(&j.location),
        teloxide::utils::html::escape(&j.work_type),
        teloxide::utils::html::escape(&j.salary_text),
        (score * 100.0).min(100.0),
        teloxide::utils::html::escape(&j.apply_url),
    )
}

pub fn job_actions_keyboard(job_id: i64, apply_url: &str) -> InlineKeyboardMarkup {
    let u = reqwest::Url::parse(apply_url).unwrap_or_else(|_| {
        reqwest::Url::parse("https://example.com").expect("static url")
    });
    InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::url("Apply", u),
        InlineKeyboardButton::callback("Contacts", format!("jb:co:{job_id}")),
        InlineKeyboardButton::callback("Skip", format!("jb:sk:{job_id}")),
    ]])
}

pub fn contacts_text(rows: &[(String, String, Option<String>, Option<String>, Option<String>)]) -> String {
    let mut s = String::new();
    for (name, title, li, em, tip) in rows {
        s.push_str(&format!(
            "👤 {} — {}\n",
            teloxide::utils::html::escape(name),
            teloxide::utils::html::escape(title)
        ));
        if let Some(u) = li {
            if !u.is_empty() {
                s.push_str(&format!("🔗 {}\n", teloxide::utils::html::escape(u)));
            }
        }
        if let Some(e) = em {
            if !e.is_empty() {
                s.push_str(&format!("📧 {}\n", teloxide::utils::html::escape(e)));
            }
        }
        if let Some(t) = tip {
            if !t.is_empty() {
                s.push_str(&format!("💡 {}\n", teloxide::utils::html::escape(t)));
            }
        }
        s.push('\n');
    }
    s
}
