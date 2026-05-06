CREATE TABLE IF NOT EXISTS pending_resume (
    user_id       INTEGER PRIMARY KEY REFERENCES users(telegram_id) ON DELETE CASCADE,
    profile_json  TEXT NOT NULL,
    raw_text      TEXT,
    updated_at    TEXT NOT NULL DEFAULT (datetime('now'))
);
