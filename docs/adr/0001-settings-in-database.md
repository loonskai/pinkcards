# 0001 — User settings live in the database, not config.toml

Status: accepted

## Context
All settings are in `config.toml`, read once at startup; changing anything needs a restart. We want a Settings tab in the UI (per-language features, deck mapping, prompts). Long term `config.toml` goes away and settings become per user.

## Decision
- New SQLite `settings` storage is the source of truth for user-editable settings. Changes apply live (no restart).
- For now `config.toml` only provides the initial defaults; a setting with no DB value falls back to it. "Reset to default" deletes the DB value.
- Secrets (`.env`) and infrastructure (db path, service URLs, audio dir) stay file-based and are not editable in the UI.
- Settings are included in normal DB backups.

## Consequences
- Code must read user settings through one accessor at call time, not from the startup `Settings` object.
- Shape the storage so a `user_id` can be added later without reshaping the data.
