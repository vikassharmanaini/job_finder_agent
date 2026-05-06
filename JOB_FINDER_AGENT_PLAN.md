# 🤖 RAG Job Finder Agent — Complete Architecture & Build Plan
> **Stack:** Rust · Telegram Bot · OpenRouter · RAG · Multi-Search APIs  
> **Philosophy:** Zero wasted tokens · Maximum signal · Agency-grade intelligence

---

## 📐 System Overview

```
┌─────────────────────────────────────────────────────────────────────┐
│                        TELEGRAM BOT INTERFACE                       │
│           User Resume · Preferences · Job Results · Alerts          │
└──────────────────────┬──────────────────────────────────────────────┘
                       │
┌──────────────────────▼──────────────────────────────────────────────┐
│                    ORCHESTRATION ENGINE (OpenRouter)                │
│         Router decides: which model, which tool, how much cost      │
└──┬──────────┬─────────────┬───────────────┬──────────────┬──────────┘
   │          │             │               │              │
┌──▼──┐  ┌───▼───┐  ┌──────▼──────┐  ┌────▼────┐  ┌─────▼──────┐
│ RAG │  │Search │  │   Contact   │  │  Job    │  │ Scheduler  │
│Store│  │Engine │  │   Finder    │  │ Parser  │  │  (24h)     │
└──┬──┘  └───┬───┘  └──────┬──────┘  └────┬────┘  └─────┬──────┘
   │          │             │               │              │
┌──▼──────────▼─────────────▼───────────────▼──────────────▼──────────┐
│                        SQLITE DATABASE (SQLite via sqlx)            │
│    resumes · jobs · contacts · embeddings · seen_hashes · prefs     │
└─────────────────────────────────────────────────────────────────────┘
```

---

## 📦 Module Breakdown

### Module 1 — `bot/` — Telegram Interface
**Crate:** `teloxide`

**What it does:**
- Entry point for all user interaction
- Handles command routing: `/start`, `/resume`, `/preferences`, `/jobs`, `/contacts`, `/pause`, `/status`
- Inline keyboard buttons for multi-select preferences (Remote/Hybrid/Onsite, Full/Part-time)
- Receives PDF/DOCX resume upload and forwards to Resume Analyzer
- Streams job results back as formatted Telegram messages with inline buttons (Apply / View Contacts / Skip)
- Sends daily digest at user's preferred time

**Key files:**
```
bot/
  mod.rs          ← teloxide dispatcher setup
  commands.rs     ← /start /resume /prefs /jobs /pause
  keyboards.rs    ← InlineKeyboard builders (multi-select)
  formatter.rs    ← Job card formatter for Telegram HTML
  state.rs        ← FSM: Idle → AwaitingResume → AwaitingPrefs → Active
```

**Token usage:** ZERO — no LLM calls here, pure bot logic.

---

### Module 2 — `resume/` — Resume Analyzer
**Crates:** `lopdf`, `docx-rs`, `serde_json`  
**LLM:** OpenRouter → `meta-llama/llama-3.1-8b-instruct` (cheap, fast, enough)

**What it does:**
- Extracts raw text from PDF or DOCX resume
- Sends ONE structured prompt to LLM → returns JSON profile
- Extracts: skills, years_of_experience, seniority, job_titles_fit, industries, tech_stack, education, languages, preferred_roles
- Stores embedding of resume summary in SQLite for RAG matching
- Shows user a summary card: "I see you're a **Senior Rust Engineer** with 6 years, specializing in **systems programming, WebAssembly, distributed systems**. Shall I start searching?"

**Prompt strategy (token-efficient):**
```
SYSTEM: You are a resume parser. Reply ONLY with minified JSON matching this schema: {schema}
USER: <resume_text_truncated_to_2000_chars>
```

**Key files:**
```
resume/
  mod.rs          ← orchestrates parse → analyze → store
  extractor.rs    ← PDF/DOCX → plain text
  analyzer.rs     ← LLM call → ResumeProfile struct
  embedder.rs     ← text → vector (via local model or OpenRouter)
```

---

### Module 3 — `preferences/` — User Preferences Collector
**What it does:**
- Telegram inline keyboard flow (no LLM needed — pure logic)
- Multi-select checkboxes:
  - **Work type:** Remote ✓ | Hybrid ✓ | Onsite
  - **Employment:** Full-time ✓ | Part-time | Contract | Internship
  - **Seniority:** Junior | Mid ✓ | Senior ✓ | Lead
  - **Locations:** text input (can be multiple, comma-separated)
  - **Salary range:** optional slider via text input
  - **Blacklist companies:** optional
- Persists `UserPreferences` struct to SQLite

**Token usage:** ZERO — no LLM needed.

**Key files:**
```
preferences/
  mod.rs
  schema.rs       ← UserPreferences struct
  keyboard.rs     ← multi-select keyboard state machine
```

---

### Module 4 — `search/` — Multi-Source Search Engine
**Crates:** `reqwest`, `serde`, `url`  
**APIs:** Tavily / Brave / SerpAPI / Bing (whichever key exists, auto-fallback)

**What it does:**
- Builds intelligent dork queries from ResumeProfile + UserPreferences
- Executes searches across multiple sources
- Deduplicates results by URL hash BEFORE any LLM call
- Returns raw search results for the Parser module

**Dork Query Generator (the intelligence):**
```rust
// Generates queries like:
// site:linkedin.com/jobs "rust engineer" "remote" "open to work"
// site:greenhouse.io OR site:lever.co "systems engineer" rust
// "we're hiring" "rust" "remote" site:twitter.com
// intitle:"rust developer" "apply" -"years experience"
// "careers" "rust" "distributed systems" filetype:html 2025
```

Query templates per source:
- **LinkedIn Jobs:** `site:linkedin.com/jobs {title} {location} {type}`
- **Greenhouse/Lever/Ashby:** `site:greenhouse.io OR site:lever.co OR site:ashby.com {skills}`
- **Twitter/X hiring:** `"hiring" OR "we're hiring" "{skill}" "{remote/city}" since:2024`
- **Company career pages:** `"careers" OR "jobs" "{skill_stack}" "apply now"`
- **Angel/Wellfound:** `site:wellfound.com {title} {stage}`

**Smart query rotation:** Generates 5–10 queries per cycle, staggers them to avoid rate limits.

**Key files:**
```
search/
  mod.rs          ← SearchEngine orchestrator
  dork.rs         ← DorkQueryBuilder from profile + prefs
  tavily.rs       ← Tavily API client
  brave.rs        ← Brave Search API client
  serpapi.rs      ← SerpAPI client
  bing.rs         ← Bing Search client
  provider.rs     ← Auto-fallback provider selector
  dedup.rs        ← URL hash deduplication (SQLite seen_jobs table)
```

**Token usage:** ZERO — pure API calls, no LLM.

---

### Module 5 — `parser/` — Job Page Parser & Extractor
**Crates:** `scraper`, `readability`, `regex`  
**LLM:** OpenRouter → `mistralai/mistral-7b-instruct` (only for ambiguous pages)

**What it does:**
- Fetches raw HTML of job posting URL
- Tries structured extraction FIRST (no LLM):
  - Greenhouse JSON-LD: `<script type="application/ld+json">`
  - Lever API: `{url}/api`
  - Ashby API: public GraphQL
  - LinkedIn structured data
- Falls back to LLM ONLY if structured extraction fails
- Extracts: title, company, location, work_type, salary, description_summary, required_skills, apply_url, posted_date
- Hashes job content → stores in `seen_jobs` table → skips on next cycle

**Token-saving rule:** If a URL's content hash is already in DB → skip entirely. LLM is called for MAXIMUM 20% of jobs.

**Key files:**
```
parser/
  mod.rs
  fetcher.rs      ← reqwest HTML fetcher with retry + timeout
  structured.rs   ← JSON-LD / API extraction (no LLM)
  llm_extractor.rs← Fallback LLM extraction (Mistral 7B)
  schema.rs       ← JobPosting struct
```

---

### Module 6 — `contacts/` — Contact & People Finder
**Crates:** `reqwest`, `scraper`  
**LLM:** OpenRouter → used for synthesizing contact info into actionable output

**What it does:**
- For each new job found, finds relevant people at the company:
  - Hiring Manager (if named in JD)
  - HR / Talent Acquisition
  - Engineering Manager / CTO (for senior roles)
- Search strategies:
  - `site:linkedin.com/in "{company}" "talent" OR "recruiter" OR "hiring manager"`
  - `site:linkedin.com/in "{company}" "{team}" "engineering manager"`
  - Apollo.io / RocketReach / Hunter.io public endpoints (if keys provided)
  - GitHub org members (for open source companies)
  - Company "About/Team" page scraping
- Extracts: name, title, linkedin_url, email (if findable), twitter/x handle
- Stores in `contacts` table linked to job

**Output format per job:**
```
👤 Sarah Chen — Head of Talent @ Acme Corp
   🔗 linkedin.com/in/sarahchen
   📧 s.chen@acme.com (found via Hunter.io)
   💡 Tip: She posts on LinkedIn every Tuesday — engage before applying
```

**Key files:**
```
contacts/
  mod.rs
  linkedin.rs     ← LinkedIn dork search → profile scrape
  github.rs       ← GitHub org members
  email_finder.rs ← Hunter.io / email pattern guessing
  synthesizer.rs  ← LLM: rank contacts by outreach value
```

---

### Module 7 — `rag/` — RAG Store & Matching Engine
**Crates:** `sqlx` (SQLite), `fastembed` (local embeddings, zero API cost)

**What it does:**
- Stores embeddings for:
  - User resume summary
  - Each job posting description
  - Each contact profile
- On each search cycle: cosine similarity between resume embedding and new job embeddings
- Jobs below threshold (< 0.65 similarity) are filtered out → NEVER shown to user, NEVER waste tokens
- Re-ranks remaining jobs: exact skill match bonus, recency bonus, salary bonus
- Returns top-N jobs sorted by match score

**Why local embeddings (`fastembed`)?**
- `BAAI/bge-small-en-v1.5` model: 33MB, runs on CPU, 384-dim vectors
- Zero API cost for embedding (thousands of jobs embedded for free)
- Fast: ~2ms per embedding

**Key files:**
```
rag/
  mod.rs
  store.rs        ← SQLite vec store (using sqlite-vec extension)
  embedder.rs     ← fastembed local model wrapper
  matcher.rs      ← cosine sim + re-ranking logic
  schema.rs       ← Embedding structs
```

---

### Module 8 — `orchestrator/` — OpenRouter Orchestration Brain
**The central intelligence of the system.**

**What it does:**
- Decides WHICH model to use for each task (cost vs quality tradeoff):

| Task | Model | Reason |
|------|-------|--------|
| Resume parsing | `meta-llama/llama-3.1-8b-instruct` | Cheap, structured JSON |
| Job page fallback extraction | `mistralai/mistral-7b-instruct` | Fast, cheap |
| Contact synthesis | `anthropic/claude-haiku-4-5` | Better reasoning |
| Match explanation to user | `anthropic/claude-haiku-4-5` | Friendly output |
| Weekly career strategy report | `anthropic/claude-sonnet-4-6` | Deep analysis |

- **Token budget controller:** Tracks tokens spent per user per day. Enforces caps.
- **Retry logic:** Exponential backoff on rate limits, auto-switches model on failure
- **Prompt cache awareness:** Structures prompts to maximize OpenRouter prefix caching
- **Context compression:** Before any LLM call, strips boilerplate, truncates to essentials

**Key files:**
```
orchestrator/
  mod.rs
  router.rs       ← Model selection logic
  budget.rs       ← Token budget tracker (SQLite)
  prompt.rs       ← Prompt templates + compression
  client.rs       ← OpenRouter HTTP client (reqwest)
  cache.rs        ← Response cache (avoid re-asking same thing)
```

---

### Module 9 — `scheduler/` — 24-Hour Refresh Engine
**Crates:** `tokio-cron-scheduler` or `tokio::time`

**What it does:**
- Runs full search cycle every 24 hours per active user
- Skips already-seen job URLs (hash check in SQLite — zero tokens)
- Only processes NEW jobs through parser + contacts + RAG
- Sends Telegram notification only if new matches found (no spam)
- Staggers user cycles to avoid API rate limits (e.g., user A at 08:00, user B at 08:05)
- Tracks: last_run, jobs_found, jobs_new, tokens_spent per cycle

**Cycle flow:**
```
scheduler tick
  → for each active user:
      → load prefs + resume profile
      → generate dork queries
      → run searches (search module)
      → filter seen URLs (dedup — 0 tokens)
      → fetch + parse new job pages (parser)
      → embed new jobs (local — 0 tokens)
      → RAG match against resume (local — 0 tokens)
      → find contacts for top matches (contacts)
      → rank + format results (orchestrator)
      → send Telegram digest if new matches > 0
      → update last_run + stats
```

**Key files:**
```
scheduler/
  mod.rs
  cycle.rs        ← Full search cycle logic
  stats.rs        ← Cycle stats + logging
```

---

### Module 10 — `db/` — Database Layer
**Crates:** `sqlx` with SQLite + `sqlite-vec` extension

**Schema:**

```sql
-- Users
CREATE TABLE users (
    telegram_id   INTEGER PRIMARY KEY,
    created_at    DATETIME,
    is_active     BOOLEAN DEFAULT TRUE,
    timezone      TEXT DEFAULT 'UTC'
);

-- Resume profiles (post-LLM analysis)
CREATE TABLE resume_profiles (
    id            INTEGER PRIMARY KEY,
    user_id       INTEGER REFERENCES users,
    raw_text      TEXT,           -- truncated original
    profile_json  TEXT,           -- parsed JSON
    embedding     BLOB,           -- fastembed vector
    updated_at    DATETIME
);

-- User preferences
CREATE TABLE preferences (
    user_id       INTEGER PRIMARY KEY REFERENCES users,
    work_types    TEXT,           -- JSON array: ["remote","hybrid"]
    emp_types     TEXT,           -- JSON array: ["full_time"]
    locations     TEXT,           -- JSON array
    seniority     TEXT,
    salary_min    INTEGER,
    blacklist     TEXT,           -- JSON array of company names
    updated_at    DATETIME
);

-- Seen jobs (dedup store)
CREATE TABLE seen_jobs (
    url_hash      TEXT PRIMARY KEY,
    url           TEXT,
    first_seen    DATETIME,
    user_id       INTEGER REFERENCES users
);

-- Parsed job postings
CREATE TABLE jobs (
    id            INTEGER PRIMARY KEY,
    url_hash      TEXT REFERENCES seen_jobs,
    title         TEXT,
    company       TEXT,
    location      TEXT,
    work_type     TEXT,
    salary_text   TEXT,
    description   TEXT,           -- compressed summary
    skills_json   TEXT,
    apply_url     TEXT,
    posted_date   TEXT,
    embedding     BLOB,
    match_score   REAL,
    fetched_at    DATETIME
);

-- Contacts found per company
CREATE TABLE contacts (
    id            INTEGER PRIMARY KEY,
    job_id        INTEGER REFERENCES jobs,
    name          TEXT,
    title         TEXT,
    linkedin_url  TEXT,
    email         TEXT,
    twitter       TEXT,
    relevance     REAL
);

-- Token budget tracking
CREATE TABLE token_usage (
    user_id       INTEGER,
    date          TEXT,
    tokens_in     INTEGER DEFAULT 0,
    tokens_out    INTEGER DEFAULT 0,
    cost_usd      REAL DEFAULT 0.0
);

-- Cycle logs
CREATE TABLE cycle_logs (
    id            INTEGER PRIMARY KEY,
    user_id       INTEGER,
    run_at        DATETIME,
    jobs_searched INTEGER,
    jobs_new      INTEGER,
    jobs_matched  INTEGER,
    tokens_spent  INTEGER,
    duration_ms   INTEGER
);
```

---

## 🏗️ Project Structure

```
job-finder-agent/
├── Cargo.toml
├── .env.example
├── README.md
├── migrations/
│   └── 001_init.sql
├── src/
│   ├── main.rs                 ← tokio runtime + bot init + scheduler spawn
│   ├── config.rs               ← env vars, API keys, feature flags
│   ├── error.rs                ← unified AppError type
│   ├── bot/
│   ├── resume/
│   ├── preferences/
│   ├── search/
│   ├── parser/
│   ├── contacts/
│   ├── rag/
│   ├── orchestrator/
│   ├── scheduler/
│   └── db/
└── models/
    └── bge-small-en-v1.5/      ← local embedding model (downloaded on first run)
```

---

## 📦 Cargo.toml Dependencies

```toml
[dependencies]
# Async runtime
tokio = { version = "1", features = ["full"] }

# Telegram bot
teloxide = { version = "0.12", features = ["macros", "webhooks"] }

# HTTP client
reqwest = { version = "0.12", features = ["json", "rustls-tls"] }

# Serialization
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# Database
sqlx = { version = "0.7", features = ["sqlite", "runtime-tokio", "macros"] }

# Local embeddings (zero API cost)
fastembed = "3"

# Document parsing
lopdf = "0.32"                  # PDF text extraction
docx-rs = "0.4"                 # DOCX parsing

# HTML parsing
scraper = "0.19"

# Scheduling
tokio-cron-scheduler = "0.10"

# Utilities
sha2 = "0.10"                   # URL hashing for dedup
uuid = { version = "1", features = ["v4"] }
chrono = { version = "0.4", features = ["serde"] }
tracing = "0.1"
tracing-subscriber = "0.3"
anyhow = "1"
thiserror = "1"
dotenvy = "0.15"
```

---

## 🔑 Environment Variables

```properties
# Telegram
TELEGRAM_BOT_TOKEN=

# OpenRouter (LLM orchestration)
OPENROUTER_API_KEY=

# Search APIs (at least ONE required)
TAVILY_API_KEY=
BRAVE_API_KEY=
SERPAPI_API_KEY=
BING_SEARCH_API_KEY=

# Database
DATABASE_URL=sqlite://data/jobfinder.db

# Optional: contact enrichment
HUNTER_IO_API_KEY=

# Token budget per user per day (in USD)
DAILY_TOKEN_BUDGET_USD=0.10

# Search cycle interval (hours)
SEARCH_INTERVAL_HOURS=24

# RAG match threshold (0.0 - 1.0)
MATCH_THRESHOLD=0.65

# Max jobs to show per digest
MAX_JOBS_PER_DIGEST=10
```

---

## 🧠 OpenRouter Orchestration Strategy

```
                    ┌─────────────────────────┐
                    │     TASK ROUTER          │
                    │  (orchestrator/router.rs)│
                    └──────────┬──────────────┘
                               │
         ┌─────────────────────┼─────────────────────┐
         │                     │                     │
    ┌────▼────┐          ┌─────▼─────┐         ┌────▼────────┐
    │ CHEAP   │          │  MEDIUM   │         │  PREMIUM    │
    │ TASKS   │          │  TASKS    │         │  TASKS      │
    │         │          │           │         │             │
    │ Llama   │          │  Mistral  │         │ Claude      │
    │ 3.1 8B  │          │  7B       │         │ Haiku/Sonnet│
    │         │          │           │         │             │
    │• Resume │          │• Job page │         │• Contact    │
    │  parse  │          │  fallback │         │  synthesis  │
    │• Query  │          │  extract  │         │• Match      │
    │  gen    │          │• Skills   │         │  explain    │
    │         │          │  extract  │         │• Strategy   │
    └─────────┘          └───────────┘         │  report     │
                                               └─────────────┘

CACHING STRATEGY:
- System prompts: always identical → OpenRouter prefix cache hit
- Resume embedding: stored locally → never re-embedded
- Job content hash: seen? → skip entirely (0 tokens)
- Search results: cache for 6 hours → avoid duplicate API calls
```

---

## 🤖 Telegram Bot User Flow

```
/start
  └─→ Welcome message + /resume command prompt

/resume [upload PDF or DOCX]
  └─→ "Analyzing your resume..." (spinner)
  └─→ Shows extracted profile card
  └─→ "Does this look right? [✅ Yes] [✏️ Edit]"
  └─→ On confirm → /preferences

/preferences
  └─→ Multi-select keyboard:
      Work type:    [✓ Remote] [✓ Hybrid] [ Onsite]
      Employment:   [✓ Full-time] [ Part-time] [ Contract]
      Seniority:    [ Junior] [✓ Mid] [✓ Senior]
      Location:     "Type locations (or 'worldwide')"
  └─→ "Great! I'll search for jobs every 24 hours."
  └─→ First search begins immediately

[24h cycle — automatic]
  └─→ "🎯 Found 7 new matches today!"
      ┌────────────────────────────────┐
      │ 🏢 Rust Engineer @ FerroCloud  │
      │ 💰 $140k–$180k · 🌍 Remote     │
      │ ⭐ 94% match                   │
      │ [Apply] [Contacts] [Skip]      │
      └────────────────────────────────┘

[Contacts button]
  └─→ "👤 Alex Park — Engineering Manager
        🔗 linkedin.com/in/alexpark
        📧 alex@ferrocloud.io
        💡 Posted about Rust async last week"

/status
  └─→ Stats: jobs found, matched, tokens spent, next run at

/pause / /resume_search
  └─→ Pause/resume 24h cycle
```

---

## 🗺️ Build Plan (Phased Roadmap)

### Phase 1 — Foundation (Week 1)
**Goal:** Bot is alive, can receive resume, store preferences.

- [ ] Set up Cargo workspace, modules, error types
- [ ] `db/` — SQLite schema + sqlx migrations
- [ ] `bot/` — teloxide setup, basic command routing (`/start`, `/help`)
- [ ] `preferences/` — inline keyboard multi-select flow
- [ ] `config.rs` — env var loading with validation

**Milestone:** User can `/start`, upload prefs, data saves to SQLite.

---

### Phase 2 — Resume Intelligence (Week 1–2)
**Goal:** Resume → structured profile via LLM.

- [ ] `resume/extractor.rs` — PDF (lopdf) + DOCX (docx-rs) → plain text
- [ ] `resume/analyzer.rs` — OpenRouter call → ResumeProfile JSON
- [ ] `resume/embedder.rs` — fastembed local model integration
- [ ] Bot flow: receive file → analyze → show card → confirm

**Milestone:** `/resume` command fully works, profile stored with embedding.

---

### Phase 3 — Search Engine (Week 2)
**Goal:** Dork queries fire, raw results come back, deduplication works.

- [ ] `search/dork.rs` — DorkQueryBuilder from profile + prefs
- [ ] `search/tavily.rs` + `brave.rs` + `serpapi.rs` + `bing.rs` — API clients
- [ ] `search/provider.rs` — auto-fallback logic (try Tavily → Brave → Bing)
- [ ] `search/dedup.rs` — URL hash → seen_jobs check
- [ ] Unit tests: verify dork query quality for 5 different profiles

**Milestone:** Running a search cycle returns deduplicated, fresh job URLs.

---

### Phase 4 — Job Parser (Week 2–3)
**Goal:** URLs → structured JobPosting structs, minimal LLM usage.

- [ ] `parser/fetcher.rs` — reqwest with retry, robots.txt awareness
- [ ] `parser/structured.rs` — JSON-LD, Greenhouse API, Lever API, Ashby GraphQL
- [ ] `parser/llm_extractor.rs` — fallback Mistral 7B extraction
- [ ] RAG embedding of each new job (fastembed)
- [ ] Store to `jobs` table

**Milestone:** 80%+ of jobs parsed without LLM. Token burn minimal.

---

### Phase 5 — RAG Matching (Week 3)
**Goal:** Resume ↔ Jobs cosine similarity ranking.

- [ ] `rag/store.rs` — sqlite-vec integration for vector storage
- [ ] `rag/matcher.rs` — cosine similarity, threshold filter, re-ranking
- [ ] Integration: after parsing, all new jobs ranked against user resume
- [ ] Bot: show only top-N matched jobs

**Milestone:** User sees only relevant jobs. Low-match junk filtered out.

---

### Phase 6 — Contact Finder (Week 3–4)
**Goal:** For each top-match job, find real humans to contact.

- [ ] `contacts/linkedin.rs` — dork search → profile URL scraping
- [ ] `contacts/email_finder.rs` — pattern guessing + Hunter.io
- [ ] `contacts/synthesizer.rs` — LLM ranks contacts by outreach value
- [ ] Store to `contacts` table, link to job

**Milestone:** Each job card has 1–3 contacts with LinkedIn + email.

---

### Phase 7 — Scheduler + Full Cycle (Week 4)
**Goal:** Everything runs automatically every 24 hours.

- [ ] `scheduler/cycle.rs` — full pipeline wired together
- [ ] User staggering logic (avoid rate limit spikes)
- [ ] `/status` command showing cycle stats
- [ ] Telegram digest: only sent if new matches found
- [ ] `/pause` and `/resume_search` commands

**Milestone:** Bot runs unattended, user wakes up to fresh job matches.

---

### Phase 8 — Intelligence Tuning (Week 4–5)
**Goal:** Smarter queries, better matches, less noise.

- [ ] A/B test dork query templates → track click rate on Apply button
- [ ] Tune RAG threshold per user based on feedback (Skip = negative signal)
- [ ] Weekly career strategy report (Claude Sonnet): "Here are 3 companies where you'd have strong culture fit based on your GitHub and resume"
- [ ] Token budget dashboard in `/status`
- [ ] Add `HUNTER_IO_API_KEY` support for verified emails

---

### Phase 9 — Hardening (Week 5)
- [ ] Rate limit handling for all APIs (exponential backoff)
- [ ] Graceful shutdown (save state on SIGTERM)
- [ ] Docker container + `docker-compose.yml`
- [ ] Systemd service file for VPS deployment
- [ ] Prometheus metrics endpoint (jobs_found_total, tokens_spent_total, etc.)
- [ ] Backup: daily SQLite dump to local file

---

## ⚡ Token Efficiency Design

| Operation | Tokens Used | Notes |
|-----------|-------------|-------|
| URL dedup check | **0** | SQLite hash lookup |
| Local embedding | **0** | fastembed, runs on CPU |
| Structured job extraction | **0** | JSON-LD / public APIs |
| RAG matching | **0** | Local cosine similarity |
| Resume parse (one-time) | ~800 in / ~300 out | Llama 3.1 8B, done once |
| Job LLM fallback (20% of jobs) | ~400 in / ~200 out | Mistral 7B |
| Contact synthesis (top 5 jobs) | ~300 in / ~150 out | Claude Haiku |
| User-facing job card (top 5) | ~200 in / ~300 out | Claude Haiku |
| **Total per daily cycle** | **~5,000–8,000 tokens** | **~$0.002–0.004 USD** |

---

## 🚀 Quick Start After Build

```bash
# 1. Clone and setup
git clone <your-repo>
cd job-finder-agent
cp .env.example .env
# Fill in .env

# 2. Setup DB
cargo install sqlx-cli
sqlx database create
sqlx migrate run

# 3. Run
cargo run --release

# 4. In Telegram: @YourBot
# /start → /resume → upload PDF → set preferences → done
```

---

## 🔒 Key Design Decisions

1. **Why Rust?** Zero-cost async, tiny binary (~10MB), minimal RAM on VPS, safe concurrency for multi-user scheduler.

2. **Why local embeddings?** `fastembed` with BGE-small: 33MB model, 0 API cost, handles 10,000 job embeddings for free. API embeddings would cost $0.02/1K tokens — significant at scale.

3. **Why SQLite not Postgres?** Single-file DB, zero infra, works perfectly for 1–100 users. Swap to Postgres via sqlx feature flag when scaling.

4. **Why OpenRouter not direct APIs?** Single key, auto-fallback across providers, prefix caching support, unified billing. If Claude goes down, Mistral takes over automatically.

5. **Why dork queries over job board APIs?** LinkedIn/Indeed APIs are expensive or restricted. Dork queries via search APIs find jobs on Greenhouse, Lever, Ashby, company sites — often before they're aggregated.

6. **Token budget enforcement:** Hard cap per user per day. If budget exhausted → skip LLM fallback, show raw structured results only. Never surprises on API bill.
