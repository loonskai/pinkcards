# Implementation prompt — Settings tab, job progress & cancel, editable prompts

You are implementing features in the **pinkcards** repo (`/Users/loonskai/Code/pinkcards`): a local app that turns Kindle/Zotero/Sheets highlights into Anki cloze cards. Backend: Python/FastAPI (`backend/app/`, run with uv). UI: React + Vite (`ui/src/`). Read `README.md`, `CONTEXT.md` (glossary) and `docs/adr/` first. The decisions below are **settled**. Don't re-open them, and ask only if something is truly blocking.

## Constraints
- **Do not touch the Reverso work.** `backend/app/sources/reverso_auth.py`, `backend/tests/test_reverso_auth.py`, the `[reverso]` config and related uncommitted changes are out of scope. Leave them as they are and don't add Reverso to any new UI.
- Single local user. No login, no users table (ADR 0001).
- Secrets (`.env`) and infrastructure settings (db path, backup dir, service URLs, audio dir, apkg) stay file-based and are **not** editable in the UI.
- Don't change the Anki note type or fields. Don't add new heavy dependencies, and don't add a websocket/SSE stack (polling is enough).
- Keep the existing tests green (`npm test`) and add tests for new backend behaviour (follow `backend/tests/` style: fake generator/TTS/Anki, in-memory store).
- Use the glossary terms from `CONTEXT.md` in code and UI text.

## Current state (for orientation)
- `backend/app/config.py`: `load_settings()` reads `config.toml` + `.env` **once at startup** into `Settings`. Helpers `tts_enabled(lang)`, `details_enabled(lang)`, `details_languages`, `supported_languages` (= keys of `anki.decks`).
- `backend/app/api.py`: blocking endpoints. `POST /api/sync`, `/api/cards/approve`, and per-card `/regenerate`, `/language`, `/another-meaning`, `/new-form`, `/regenerate-audio`, `/regenerate-details`, `/resend-to-anki`, plus `/api/push` and `/api/export`.
- `backend/app/service.py`: `Service.sync()` (fetch_all → loop over `pending_notes(max_cards_per_sync)` → `gen.generate`), `approve(ids)` (validate → maybe `regenerate_details` → status approved → `ensure_audio`), `push()`, `export_apkg()`. `card.deck` is copied from `s.anki.decks` at generation/edit time.
- `backend/app/generator/prompt.py`: hardcoded `SYSTEM_V1` (= `SYSTEM_V2`), `DETAILS_RULES` (embedded in both system prompts), `DETAILS_SYSTEM`, `build_user_prompt`, `build_details_prompt`. `backend/app/generator/openrouter.py` uses them. Cards store `model` and `prompt_version` (`"v2"` from config).
- `backend/app/tts/openrouter.py`: `POST /api/v1/audio/speech` with `{model, input, voice, response_format}`. No style instruction yet.
- `backend/app/store/db.py`: SQLite with numbered migrations in `backend/app/store/migrations/` (`001`–`003` exist; next is `004_…sql`).
- `ui/src/App.tsx`: status bar, toolbar (Sync / Push / Export / Confirm), status filters, language tabs, card list (`ui/src/CardView.tsx`). `run()` shows a busy label only.

---

## Feature 1 — User settings store (foundation, ADR 0001)
- Migration `004_settings.sql`: a `settings` key/value table (`key TEXT PRIMARY KEY, value TEXT /*JSON*/, updated_at`). Shape it so a `user_id` column can be added later.
- A `UserSettings` accessor (e.g. `backend/app/user_settings.py`) that returns effective values: **the DB value if set, otherwise the `config.toml` default**. Code must read user settings **at call time** through this accessor, not from the startup `Settings` snapshot, so changes apply **without restart**. Move `tts_enabled`, `details_enabled`, `details_languages`, `supported_languages` and deck lookup onto it, and update every caller (service, api `_card`, status, generator, TTS, Anki sink checks).
- Endpoints: `GET /api/settings` (effective values plus which ones are overridden, and the defaults), `PATCH /api/settings` (validate, store, log an event), `DELETE /api/settings/{key}` (reset to default).
- Settings are stored in the DB, so the normal DB backups include them.

User-editable settings in scope:
| Key | Scope | Notes |
|---|---|---|
| `languages.<lang>.deck` | per language | string or null (null = language unsupported) |
| `languages.<lang>.details` | per language | bool |
| `languages.<lang>.audio` | per language | bool |
| `languages.<lang>.voice` | per language | TTS voice name |
| `languages.<lang>.voice_instruction` | per language | TTS style instruction (Feature 4) |
| `generator.model` | global | OpenRouter model id |
| `tts.model` | global | OpenRouter speech model id |
| `prompts.card`, `prompts.details_rules`, `prompts.details` | global | Feature 4 |

Languages are a **fixed set: `en`, `pl`, `fr`**. Adding languages isn't possible in the UI.

## Feature 2 — Settings tab (UI)
A top-level **Settings** view, switched from the main card view (e.g. a "Cards / Settings" toggle in the header). The status bar stays visible. Sections:

1. **Languages**: one block per EN / PL / FR:
   - **Deck**: a dropdown of the decks that really exist in Anki (new endpoint `GET /api/anki/decks` → AnkiConnect `deckNames`), plus "None (unsupported)". If AnkiConnect is down, show the current value and disable the dropdown, with the reason as a tooltip.
   - **Details** (grammar notes): on/off.
   - **Audio**: on/off, a **voice** dropdown (voices of the configured TTS model; there's already a voice/model listing used by `anki-cloze inspect tts`, so expose it as `GET /api/tts/voices`), and a **Play sample** button (generates a short sample sentence for that language/voice/instruction through a job, then plays it; reuse the `inspect tts` sample logic).
   - A **voice instruction** text field (Feature 4).
2. **Models**: free-text `generator.model` and `tts.model`. On save, check them against the OpenRouter models API: the generator model must exist and support structured outputs, and the TTS model must be a speech model. Reject with a clear message if not.
3. **Prompts**: Feature 4.

Each field shows when it is overridden and has **Reset to default**. Save per field or per section. Show validation errors inline.

### What happens to existing cards when a setting changes
- **Deck changed**: cards not yet in Anki (generated / approved / failed) follow the new mapping. Resolve the deck from current settings at approve/push time, or update unsent cards' `deck` when the mapping is saved. Pick one and test it. Sent/exported cards are **not** touched. Deck → None: new notes are parked as unsupported (existing `requeue_unsupported` logic keeps working), and unsent cards can't be approved ("no deck for language").
- **Details/audio turned off**: applies from now on. Existing notes/audio stay, and Push no longer requires audio for that language.
- **Details/audio turned on**: **no automatic backfill** (no surprise cost). The existing per-card "Regenerate notes" / "Regenerate audio" buttons handle old cards.
- **Prompt / voice / instruction changed**: only future generations use it. Nothing is regenerated automatically.
- **Model changed**: used by the next call. A running job keeps the settings it started with (take a snapshot when the job starts).

## Feature 3 — Progress bar + cancel for long-running actions (ADR 0002)
**Backend**
- An in-process job registry (e.g. `backend/app/jobs.py`) running jobs in a worker thread. A job has `id, kind, card_id?, status (running|done|cancelled|failed), phase, done, total, current_item, result, error, started_at`.
- `POST <action>` now **starts a job** and returns `{job_id}` (202). `GET /api/jobs/{id}` returns the job. `GET /api/jobs?active=true` lists running jobs (so the UI can resume after reload). `POST /api/jobs/{id}/cancel`.
- Service loops get a `progress(phase, done, total, item)` callback and a `cancelled()` check **between items**. Keep the service functions usable synchronously (tests) by making these parameters optional.
- **Sync**: phase "Fetching sources" (one step per source), then "Generating N/M" (M = number of pending notes taken, ≤ `max_cards_per_sync`), with `current_item` = the note text. **Cancel**: stop at the next item boundary. The in-flight LLM call finishes and its card is **kept**. Unprocessed notes stay pending. Nothing is rolled back. The result report says it was cancelled and how many were processed.
- **Approve selected**: progress per card ("Approving 3/12 · audio for *pain*"). Cancel stops at the next card: cards already approved stay approved, the rest are untouched.
- **Single-card LLM/TTS actions** (regenerate, change language, another meaning, new form, regenerate audio, regenerate notes, play sample): run as jobs. **Cancel = discard the result** when the call returns, so the card stays unchanged (the call may still be billed). Don't persist anything from a cancelled single-card job. This means the service must compute first and write only if not cancelled.
- **Push / Export**: run as jobs with progress (`done/total` cards). **No cancel.**
- **Concurrency**: at most one Sync **or** Approve job at a time (they exclude each other). Card jobs may run in parallel on different cards, but only one job per card. Push/Export exclude Sync/Approve. A conflicting start → **409** with a reason. The existing preconditions (e.g. sync disabled per `collect_status`) still return 409 before a job is created.
- Jobs are in memory only. A restart loses job state, but per-item work is already persisted.

**UI**
- A small `useJob` hook/poller (every ~0.5–1 s) shared by all actions.
- Sync button → while running, an inline progress bar with phase, `done/total`, current word, and a **Cancel** button. The same goes for Approve selected, and for Push/Export without Cancel.
- Card actions → a spinner on that card's button plus a **Cancel** button on the card. Other cards stay usable.
- On load, call `GET /api/jobs?active=true` and reattach to running jobs.
- When a job finishes, show its result in the existing message area and reload cards/status as `run()` does today.

## Feature 4 — Editable prompts
- Editable texts, each with its default = the current constant in `backend/app/generator/prompt.py`:
  - `prompts.card`: the card/sentence system prompt (today `SYSTEM_V1` without the details block),
  - `prompts.details_rules`: `DETAILS_RULES` (inserted into both system prompts as today),
  - `prompts.details`: the "Regenerate notes" system prompt (`DETAILS_SYSTEM` without the rules block).
  Store the templates with an explicit placeholder for the rules (e.g. `{details_rules}`) or join them in code, but the effective prompt for default settings must be **byte-identical to today's**, and a test must check that.
- **Not editable**: the JSON output schema and the user-message builders (`build_user_prompt`, `build_details_prompt`). These are code, and editing prose must not change the fields the code expects. The Prompts UI should say this.
- Prompt editing is **global** (not per language) for now.
- Cards record **which prompt made them**: replace the fixed `prompt_version` value with a short hash of the effective system prompt(s) (keep the column; also keep the old `"v2"` value readable for old cards). Remove `generator.prompt_version` from being user-relevant.
- **Voice instruction** (per language, default empty): a style instruction for TTS (e.g. "Read slowly and clearly, Parisian accent"). **First verify against the live OpenRouter speech API** (`POST /api/v1/audio/speech`, Google Gemini TTS models) whether a separate instruction parameter is supported (e.g. `instructions`). If it is, send it there. If not, use the Gemini-accepted form of prepending a style direction to the input, and make sure the direction isn't spoken. Document what you found in `README.md` (Audio section).
  - The instruction must be part of the audio hash (`text_hash` / `audio_filename` in `backend/app/tts/base.py`), so that changing it doesn't silently reuse old audio. Existing audio stays valid until it's regenerated: decide whether the hash covers only the text (then store the instruction used separately) or text+instruction, and keep old files valid when the instruction is empty.
- UI: large textareas with **Reset to default**, a "modified" marker, and a short warning that changes affect only future generations.

## Docs to update
- `README.md`: Settings tab (what's live-editable and what's still in files, and that config.toml values are now only defaults), the progress/cancel behaviour, editable prompts, and voice instruction findings.
- `CONTEXT.md`: add terms such as **Job**, **User setting**, **Prompt** if their meaning changes.
- New ADRs in `docs/adr/` only for decisions you make that aren't already covered (e.g. deck resolution strategy, audio hash with instruction).

## Acceptance checklist
- [ ] Changing deck/details/audio/voice/models/prompts in Settings takes effect **without restarting** the backend.
- [ ] Reset to default restores the `config.toml` / built-in value.
- [ ] Sync shows phase + N/M + current word. Cancel stops after the current note, and kept/pending counts are correct.
- [ ] Approve selected shows progress and can be cancelled the same way.
- [ ] Each single-card LLM/TTS action shows a per-card spinner. Cancel leaves the card unchanged.
- [ ] Push/Export show progress.
- [ ] Conflicting jobs are refused with 409, and a page reload re-attaches to a running job.
- [ ] With default settings, generated prompts are byte-identical to today's (test).
- [ ] Voice instruction verified against the API and documented. Changing it invalidates audio for regeneration.
- [ ] `npm test` passes, with new tests for settings fallback/reset, deck change on unsent cards, job cancel semantics (batch keeps in-flight result; single-card discards), and concurrency refusal.
- [ ] Reverso files are untouched.

---

## Follow-up (not in this session)
Move source settings into the Settings tab as well: Readwise `pink_filter`, Zotero `annotation_type`/`color`, Google Sheets spreadsheet IDs per language and `sheet_name`, Reverso on/off, and `sync.max_cards_per_sync`. After that, remove `config.toml` for user settings entirely (only infrastructure stays file-based), and add real per-user scoping (`user_id`).
