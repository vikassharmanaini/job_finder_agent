//! Inline keyboards for preference toggles — callback prefix `pf:`.

use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup};

use super::schema::UserPreferences;

fn toggle_row(label: &str, field: &str, value: &str, active: bool) -> Vec<InlineKeyboardButton> {
    let mark = if active { "✓ " } else { "" };
    vec![InlineKeyboardButton::callback(
        format!("{mark}{label}"),
        format!("pf:{field}:{value}"),
    )]
}

pub fn preferences_keyboard(p: &UserPreferences) -> InlineKeyboardMarkup {
    let mut rows: Vec<Vec<InlineKeyboardButton>> = Vec::new();
    rows.push(toggle_row("Remote", "work", "remote", p.work_types.contains(&"remote".into())));
    rows.push(toggle_row("Hybrid", "work", "hybrid", p.work_types.contains(&"hybrid".into())));
    rows.push(toggle_row("Onsite", "work", "onsite", p.work_types.contains(&"onsite".into())));
    rows.push(toggle_row(
        "Full-time",
        "emp",
        "full_time",
        p.emp_types.contains(&"full_time".into()),
    ));
    rows.push(toggle_row(
        "Part-time",
        "emp",
        "part_time",
        p.emp_types.contains(&"part_time".into()),
    ));
    rows.push(toggle_row(
        "Contract",
        "emp",
        "contract",
        p.emp_types.contains(&"contract".into()),
    ));
    rows.push(toggle_row(
        "Internship",
        "emp",
        "internship",
        p.emp_types.contains(&"internship".into()),
    ));
    rows.push(toggle_row("Junior", "sen", "junior", p.seniority.contains(&"junior".into())));
    rows.push(toggle_row("Mid", "sen", "mid", p.seniority.contains(&"mid".into())));
    rows.push(toggle_row("Senior", "sen", "senior", p.seniority.contains(&"senior".into())));
    rows.push(toggle_row("Lead", "sen", "lead", p.seniority.contains(&"lead".into())));
    rows.push(vec![InlineKeyboardButton::callback("Done — save", "pf:done")]);
    InlineKeyboardMarkup::new(rows)
}

pub fn apply_toggle(prefs: &mut UserPreferences, field: &str, value: &str) {
    match field {
        "work" => toggle_vec(&mut prefs.work_types, value),
        "emp" => toggle_vec(&mut prefs.emp_types, value),
        "sen" => toggle_vec(&mut prefs.seniority, value),
        _ => {}
    }
}

fn toggle_vec(v: &mut Vec<String>, item: &str) {
    let s = item.to_string();
    if let Some(i) = v.iter().position(|x| x == &s) {
        v.remove(i);
    } else {
        v.push(s);
    }
}
