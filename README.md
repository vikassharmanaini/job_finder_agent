# Job Finder Agent

Rust + Telegram + OpenRouter + local embeddings (`fastembed`) job discovery agent. See `JOB_FINDER_AGENT_PLAN.md` for architecture.

## Prerequisites

- Rust 1.75+ (edition 2021)
- `TELEGRAM_BOT_TOKEN`, `OPENROUTER_API_KEY`, and **at least one** search API key (`TAVILY_API_KEY`, etc.)

## Setup

```bash
cp .env.example .env
# Fill in secrets

# Optional: install sqlx-cli for manual migrate
cargo install sqlx-cli --no-default-features --features sqlite

mkdir -p data
# App runs migrations on startup; or:
# sqlx database create # if using sqlx-cli with DATABASE_URL
# sqlx migrate run
```

## Run

```bash
cargo run --release
```

First run downloads the embedding model (`BAAI/bge-small-en-v1.5`) via `fastembed`.

## Systemd (example)

Create `/etc/systemd/system/job-finder-agent.service`:

```ini
[Unit]
Description=Job Finder Telegram Agent
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=jobfinder
WorkingDirectory=/opt/job-finder-agent
EnvironmentFile=/opt/job-finder-agent/.env
ExecStart=/opt/job-finder-agent/target/release/job-finder-agent
Restart=on-failure
RestartSec=10

[Install]
WantedBy=multi-user.target
```

Reload and enable:

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now job-finder-agent
```

## Metrics

Prometheus scrape target defaults to `METRICS_BIND` (`127.0.0.1:9898/metrics`).

## Backups

Schedule SQLite copies or dumps on the host, for example daily:

```bash
sqlite3 data/jobfinder.db ".backup 'data/backups/jobfinder-$(date +%F).db'"
```

## Compliance

Respect site terms and rate limits when using search and scraping features.
