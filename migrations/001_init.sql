-- Users
CREATE TABLE IF NOT EXISTS users (
    telegram_id   INTEGER PRIMARY KEY,
    created_at    TEXT NOT NULL DEFAULT (datetime('now')),
    is_active     INTEGER NOT NULL DEFAULT 1,
    search_paused INTEGER NOT NULL DEFAULT 0,
    timezone      TEXT NOT NULL DEFAULT 'UTC',
    last_stagger_mins INTEGER NOT NULL DEFAULT 0,
    last_cycle_at TEXT,
    last_weekly_report_at TEXT
);

-- Resume profiles (post-LLM analysis)
CREATE TABLE IF NOT EXISTS resume_profiles (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id       INTEGER NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    raw_text      TEXT,
    profile_json  TEXT NOT NULL,
    embedding     BLOB,
    updated_at    TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(user_id)
);

-- User preferences
CREATE TABLE IF NOT EXISTS preferences (
    user_id       INTEGER PRIMARY KEY REFERENCES users(telegram_id) ON DELETE CASCADE,
    work_types    TEXT NOT NULL DEFAULT '[]',
    emp_types     TEXT NOT NULL DEFAULT '[]',
    locations     TEXT NOT NULL DEFAULT '[]',
    seniority     TEXT NOT NULL DEFAULT '[]',
    salary_min    INTEGER,
    blacklist     TEXT NOT NULL DEFAULT '[]',
    tuning_json   TEXT,
    updated_at    TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Seen jobs per user (dedup)
CREATE TABLE IF NOT EXISTS seen_jobs (
    user_id       INTEGER NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    url_hash      TEXT NOT NULL,
    url           TEXT NOT NULL,
    first_seen    TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (user_id, url_hash)
);

CREATE INDEX IF NOT EXISTS idx_seen_jobs_user ON seen_jobs(user_id);

-- Parsed job postings (per user)
CREATE TABLE IF NOT EXISTS jobs (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id       INTEGER NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    url_hash      TEXT NOT NULL,
    title         TEXT,
    company       TEXT,
    location      TEXT,
    work_type     TEXT,
    salary_text   TEXT,
    description   TEXT,
    skills_json   TEXT,
    apply_url     TEXT,
    posted_date   TEXT,
    embedding     BLOB,
    match_score   REAL,
    fetched_at    TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(user_id, url_hash)
);

CREATE INDEX IF NOT EXISTS idx_jobs_user ON jobs(user_id);

-- Contacts found per job
CREATE TABLE IF NOT EXISTS contacts (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id        INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    name          TEXT,
    title         TEXT,
    linkedin_url  TEXT,
    email         TEXT,
    twitter       TEXT,
    relevance     REAL,
    synthesis     TEXT
);

CREATE INDEX IF NOT EXISTS idx_contacts_job ON contacts(job_id);

-- Token budget tracking
CREATE TABLE IF NOT EXISTS token_usage (
    user_id       INTEGER NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    date          TEXT NOT NULL,
    tokens_in     INTEGER NOT NULL DEFAULT 0,
    tokens_out    INTEGER NOT NULL DEFAULT 0,
    cost_usd      REAL NOT NULL DEFAULT 0.0,
    PRIMARY KEY (user_id, date)
);

-- Cycle logs
CREATE TABLE IF NOT EXISTS cycle_logs (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id       INTEGER NOT NULL REFERENCES users(telegram_id) ON DELETE CASCADE,
    run_at        TEXT NOT NULL DEFAULT (datetime('now')),
    jobs_searched INTEGER NOT NULL DEFAULT 0,
    jobs_new      INTEGER NOT NULL DEFAULT 0,
    jobs_matched  INTEGER NOT NULL DEFAULT 0,
    tokens_spent  INTEGER NOT NULL DEFAULT 0,
    duration_ms   INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_cycle_logs_user ON cycle_logs(user_id);
