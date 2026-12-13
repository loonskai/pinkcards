# pinkcards — Kindle/Zotero/Sheets → Anki cloze cards

A local pipeline. Pink highlights from Kindle (via Readwise) and underlined text in Zotero, plus Google Sheets word lists, go to an LLM that writes cloze cards. You review each card in a web UI, then push it to Anki through AnkiConnect, or export an `.apkg`.

Everything runs on your machine. Nothing is ever written back to any source.

```
Readwise / Zotero / Google Sheets → SQLite store → generator (OpenRouter) → review UI → AnkiConnect / .apkg
```

## Requirements

| Tool | Needed for |
|---|---|
| [Rust](https://rustup.rs/) (stable, edition 2024) + cargo | Backend (`server/`, binary `anki-cloze`) |
| [uv](https://docs.astral.sh/uv/) | Legacy Python backend (`backend/`), only until it is removed |
| Node.js ≥ 18 + npm | UI and the `npm run dev` launcher |
| Zotero 7+ (desktop, running) | Zotero source |
| Anki (desktop, running) + [AnkiConnect](https://ankiweb.net/shared/info/2055492159) add-on | Push to Anki |

## Quick start

```bash
npm run install:all:rust   # root deps + ui deps + `cargo build`
cp .env.example .env       # then fill in the two keys below
npm run dev:rust           # backend (`anki-cloze serve`) on :8000, UI on http://localhost:5173
npm run test:rust            # backend tests (`cargo test`, no network or Anki needed)
```

Running the server alone: `cargo run --manifest-path server/Cargo.toml -- serve [--port 8000]`. It reads `config.toml` from the repo root, or the file named by `ANKI_CLOZE_CONFIG`, and `.env` from the same directory.

> Until the Python backend is removed, `npm run dev` / `npm test` / `npm run install:all` still run the old uv-based backend; the `:rust` variants run the Rust one.

`.env` (git-ignored):

```
OPENROUTER_API_KEY=...     # https://openrouter.ai/keys
READWISE_TOKEN=...         # https://readwise.io/access_token
```

All other settings live in `config.toml`. **`.env` and infrastructure settings in `config.toml` (DB path, backup dir, service URLs, audio dir, apkg, source filters) are read at startup**, so restart `npm run dev` after editing them. User-editable settings (per-language decks, details, audio/voice/instructions, models, and prompts) are managed live in the **Settings** tab in the UI and stored in SQLite (falling back to `config.toml` as defaults).

Open the UI and look at the status bar at the top. Each service (Readwise, Zotero, Google, AnkiConnect, OpenRouter) shows ok or down, and hovering a pill shows the reason. Sync needs OpenRouter plus at least one source, and Push needs AnkiConnect. The sections below walk through making each one green.

## Setup, step by step

### 1. OpenRouter

- Put your key in `.env`.
- `generator.model` in `config.toml` must be an exact model ID that supports **structured outputs**. The default is `anthropic/claude-opus-4.8`. Some models, such as `anthropic/claude-opus-4.1`, don't support it, and OpenRouter answers `404 No endpoints found`. The model list at openrouter.ai/models shows supported parameters and current prices.

### 2. Readwise (Kindle)

```bash
anki-cloze inspect readwise --limit 5
```

Look at how a pink highlight arrives, either as a `tags` entry named "pink" or as a `color` field, and set the filter to match:

```toml
[readwise]
pink_filter = "tag:pink"            # or "color:pink", or "tag:pink|color:pink"
```

The export pagination field is assumed to be `nextPageCursor`. If `inspect` shows something different, tell me or change `server/src/sources/readwise.rs`.

### 3. Zotero

1. In Zotero: Settings → Advanced → tick "Allow other applications on this computer to communicate with Zotero". Keep Zotero running.
2. Words are picked up from **underline** annotations (any color). This is controlled by `annotation_type`; set it to `highlight` to go back to highlights. To also require a specific color, set `color` to its `annotationColor` value (see `anki-cloze inspect zotero`).

```toml
[zotero]
annotation_type = "underline"
color = ""                          # optional, e.g. "#ffd400"
```

Zotero's cursor only moves forward. If you change `annotation_type` or `color` after a sync, older annotations of the new kind won't be re-read.

### 4. Google Sheets (service account)

A service account has no consent screen and no token expiry. It is a robot user that you share your sheets with.

1. In [Google Cloud Console](https://console.cloud.google.com/), create a project and enable the **Google Sheets API**.
2. IAM & Admin → Service Accounts → create one → Keys → Add key → JSON. Save the file as **`secrets/google_service_account.json`**. The `secrets/` folder is git-ignored.
3. Open the JSON and copy `client_email`. It looks like `name@project.iam.gserviceaccount.com`.
4. **Share each spreadsheet with that email as Viewer.**
5. Add the spreadsheet IDs to `config.toml`. The ID is the part of the URL between `/d/` and `/edit`. Leave out any language you don't have a sheet for.

```toml
[gsheets.sheets]
pl = "1AbC..."
fr = "..."
en = "..."
```

**Sheet format** (first sheet of each spreadsheet, or set `gsheets.sheet_name`):

| A: Expression | B: Comment (optional) |
|---|---|
| skakać | |
| pain | the bread meaning |

Row 1 is skipped only if it looks like a header (`Expression`, `Word`, `Phrase`…), so you can start with a word in A1. Blank rows are skipped. Column B is passed to the LLM as an instruction. A word is identified by its column A text, not by its row number, so reordering rows or editing comments doesn't create new cards.

Status messages:
- `service account key not found` → check the file path.
- `key OK, but no spreadsheets configured` → add IDs as above.
- `share this sheet with <email> as Viewer` → a 403 or 404 on that sheet, so share it with that email.

### 5. Anki

1. Start Anki with AnkiConnect installed (it listens on `localhost:8765`).
2. The checks Push needs:
   - A note type named in `anki.note_type` (default `Cloze`) with fields exactly `Text, Expression, Translation, HINT, NOTE, Audio`, in that order (see "Audio (TTS)" below for `Audio`).
   - Every deck in `[anki.decks]` exists. By default these are `Polish`, `French` and `English 2`. Create the missing ones, or edit the names or remove languages in `config.toml`.
3. If "Cloze" turns out to be Anki's built-in note type (different fields), rename your own note type in Anki (for example "Cloze RU") and set `anki.note_type` to it. The app never renames anything for you.
4. Add a `NOTE` field to the note type if it doesn't have one yet. The back template should already show `{{NOTE}}`.
5. Add the `Audio` field and template by hand, once. See [Audio (TTS)](#audio-tts).

Languages without a deck in `[anki.decks]` are parked as "Unsupported". They become eligible again on the next Sync once you add the deck mapping.

### 6. Optional: `.apkg` fallback

Use this if you can't use AnkiConnect. The "Export .apkg" button writes a file to `exports/`, which you import into Anki by hand. Then click "Confirm .apkg imported". It needs AnkiConnect once to read your templates and CSS. For the import to land in your existing note type rather than a copy, `apkg.model_id` must be that note type's id. **Test this on a copy of your collection first.**

## Audio (TTS)

Approved cards get a spoken version of the **target-language sentence with the cloze filled in**. Russian is never read. Audio is generated when you **Approve** (so rejected cards cost nothing), not on Sync. It is stored as `data/audio/pinkcards_<card id>_<hash8>.mp3`. The hash is of the spoken text, so an edited sentence never reuses stale audio. `data/audio/` is git-ignored and **not** part of DB backups, because it can always be regenerated.

In the UI, approved/sent cards have a player and a **Regenerate audio** button. For a card already in Anki, the button also stores the new file in Anki's media folder, updates the note's `Audio` field and deletes the old file. The UI says whether the Anki note was updated. If TTS fails, approval still succeeds and the error shows on the card. **Push refuses cards that should have audio but don't.** They become `failed` with "audio missing: …", and you can fix them with Regenerate audio.

### Config

```toml
[tts]
model = "google/gemini-3.8-flash-tts"   # exact OpenRouter speech model id
format = "mp3"
audio_dir = "./data/audio"

[tts.languages.fr]
enabled = true
voice = "Kore"          # one of the model's supported_voices

[tts.languages.pl]
enabled = false         # per-language toggle; off = no audio, no cost
```

A language gets audio only if `enabled = true`, `tts.model` is set **and** that language has a non-empty `voice`. For now only French is on. Polish and English cards are unaffected. Restart after editing.

### Output format & voice instructions (verified against the live API)

`GET /api/v1/models?output_modalities=speech` lists 38 speech models. The Google ones (`google/gemini-3.8-flash-tts`, `google/gemini-3.8-flash-lite-tts`, `google/gemini-3.1-flash-tts-preview`) all have the same 30 voices (Zephyr, Puck, Charon, Kore, Fenrir, Leda, …). Their prices per 1M tokens are $0.5 in / $9 out, $0.5 in / $6 out, and $1 in / $20 out.

**Gemini TTS does not return mp3.** `POST /api/v1/audio/speech` with `response_format: "mp3"` gives `400 Gemini TTS only supports response_format="pcm"`, and `wav` is rejected by OpenRouter's schema. With `pcm` you get raw 24 kHz, 16-bit, mono audio (`content-type: audio/pcm;rate=24000;channels=1`). The app asks for `pcm` from `google/*` models and encodes it to mp3 locally (64 kbps) with [`mp3lame-encoder`](https://crates.io/crates/mp3lame-encoder), which bundles LAME, so no `ffmpeg` is needed. **Licence note:** `mp3lame-encoder`/LAME is **LGPL-3.0** and is statically linked into the `anki-cloze` binary; it sits behind one function (`pcm_to_mp3` in `server/src/tts/mp3.rs`) so it can be swapped. Other providers are asked for `mp3` directly.

**Voice instructions (`instructions` parameter).** Verified against the live OpenRouter speech endpoint with `google/gemini-3.8-flash-tts`: passing a separate `instructions` field in the `POST /api/v1/audio/speech` JSON body steers pacing and accent without speaking the instruction itself (e.g. for a 13-word French sentence: baseline 4.7s, slow instruction 12.8s, fast instruction 1.9s; prepending the direction to `input` caused the model to speak it aloud). When a language's voice instruction is non-empty, it is sent via `instructions` and included in the audio hash (`text_hash`), so changing it invalidates cached audio for regeneration while keeping existing empty-instruction audio valid.

### Picking a voice by ear

```bash
anki-cloze inspect tts                       # models, voices, format check; samples for the configured voice
anki-cloze inspect tts --voices Kore,Puck,Leda,Aoede       # one sample per voice per enabled language
```

Samples land in `data/audio/_samples/` (`fr_<model>_<voice>.mp3`). Listen, then put your pick in `tts.languages.fr.voice`. Each run makes a few small paid requests.

### One-time Anki setup (manual)

1. In Anki: Tools → Manage Note Types → select your note type (`anki.note_type`) → Fields → **Add** a field named `Audio`. It must be **last**, after `NOTE`.
2. Cards → **Back Template**: add `{{Audio}}` near the `{{NOTE}}` section. Do **not** add it to the Front Template. It would speak the answer you have to type.
3. Changing a note type's fields may make Anki ask for a one-way full sync with AnkiWeb the next time you sync. Sync all your devices first.

Until the field exists, Push is refused with "add a field named Audio to note type … -- see README". For `.apkg` export, the templates are read from your collection through AnkiConnect, so they include `{{Audio}}` once you've added it.

## Grammar and word notes ("details")

For languages with details enabled (French for now), the back of each card also gets learning notes about the sentence, in Russian with French terms kept as-is. They go into the existing **`NOTE`** field. There is no new Anki field and no change to the note type, apart from optional styling.

```toml
[details.languages.fr]
enabled = true          # per-language toggle; off = NOTE looks exactly as before

[details.languages.pl]
enabled = false
```

What you get, in this order (empty sections are left out):

```
Base form: se rendre compte (de qch)
Слияния: qu'il = que + il · du = de + le
Формы: faut → falloir (безличный) · problème (m.)
Грамматика: после «il faut que» — subjonctif présent. …
Этимология: rendre ← нар.-лат. *rendere ← лат. reddere …
Notes                                   ← source line, always last
```

- The notes are generated in the **same LLM call as the card, at Sync** (`generator.prompt_version = "v2"`). Only languages with details enabled are asked for them, and the code drops them for any other language even if the model returns them. The HTML is built in code (`server/src/generator/note.rs`). All LLM text is escaped.
- **Etymology comes from the LLM only. It is not verified against any dictionary.** The model reports its confidence. `low` or "not sure" means the line is dropped, and `medium` is shown with a trailing **(?)**. Treat it as a hint.
- If you **edit the sentence** (`text`) of a card, its notes are marked **stale** (a badge in the UI) but are not rebuilt automatically. Editing only the base form or grammar keeps them. Approving a stale card regenerates its notes first, so stale notes never reach Anki.
- **Regenerate notes** (button on generated, approved, failed and sent cards) re-asks the LLM for just the notes about the unchanged sentence, rebuilds `NOTE`, and doesn't reset approval. For a card that is **already in Anki**, it also overwrites that note's `NOTE` field through AnkiConnect (`updateNoteFields`) and tells you whether that worked. This replaces any manual edits you made to `NOTE` in Anki. Existing cards are not touched until you click it.

### Styling in Anki (optional, once)

In Anki: Tools → Manage Note Types → select your note type → Cards → **Styling**, and add:

```css
.pc-details { font-size: 0.85em; text-align: left; margin-top: 0.6em; line-height: 1.4; }
.pc-details .pc-label { font-weight: 600; }
.pc-source { font-size: 0.75em; opacity: 0.6; margin-top: 0.6em; }
```

Without it the content still shows, just unstyled. The back template should already show `{{NOTE}}`. For `.apkg` export the CSS is read from your collection, so it's included once you've added it.

## Settings tab

Switch between **Cards** and **Settings** in the header (the status bar stays visible). Changes are saved to SQLite (included in DB backups) and apply **immediately without restarting**. Every field shows a `modified` badge when overridden and has **Reset to default** to restore the `config.toml` / built-in value.

- **Languages (`EN`, `PL`, `FR`)**:
  - **Deck mapping**: dropdown of decks fetched live from AnkiConnect (`GET /api/anki/decks`), plus *None (unsupported)*. Disabled with a tooltip when AnkiConnect is down. Changing a deck updates unsent cards (`generated`, `approved`, `failed`) immediately; `sent`/`exported` cards are untouched.
  - **Details** (grammar & word notes): on/off per language. Turning on does not backfill existing cards.
  - **Audio (TTS)**: on/off, **voice** dropdown from the configured TTS model (`GET /api/tts/voices`), **Play sample** button (generates and plays a sample clip), and **Voice instruction** (optional delivery style direction).
- **Models**: `generator.model` and `tts.model`. Validated on save against the OpenRouter models API (generator models must support `structured_outputs`; TTS models must be speech models).
- **Prompts**: global system prompts (`Card system prompt`, `Details rules`, `Notes system prompt`). Only future generations use edited prompts; cards store a short hash of the effective prompts in `prompt_version` (old `"v2"` values stay readable). The JSON output schema and user-message builders are code and cannot be edited in the UI.

## Daily use

1. Add words: pink highlights in Kindle or underlines in Zotero, or rows in your sheets.
2. **Sync** backs up the database, pulls new items, and generates up to `sync.max_cards_per_sync` (50) cards. Words from Google Sheets are generated first, then Kindle/Zotero, oldest first. Repeat Sync to work through a backlog.
3. Review in the queue. You can approve, edit, regenerate (with an optional instruction), change the language, add another meaning, add a new form, or reject. Cards flagged "already known" default to skip. "Add new form" gives you another inflection of the same word.
4. **Push to Anki** sends approved cards (with their audio). Failed ones stay queued for retry.

### Background jobs, progress & cancel

Long-running actions (**Sync**, **Approve**, **Push**, **Export**, single-card LLM/TTS actions, and **Play sample**) run as in-process background jobs polled by the UI (~0.6 s). Reloading the page automatically re-attaches to any running job.

- **Batch jobs (Sync, Approve)**: show phase, `done/total`, current item, and a **Cancel** button. Cancel is cooperative: the in-flight item finishes and is kept, remaining items stay pending/unapproved, and nothing is rolled back.
- **Single-card jobs**: show a spinner and **Cancel** button on that card while other cards remain usable. Cancelling discards the result when the call returns so the card stays unchanged.
- **Push / Export**: report progress (`done/total`) and cannot be cancelled.
- **Concurrency**: Sync, Approve, Push, and Export exclude each other; card jobs may run in parallel on different cards (one per card). Conflicting starts return HTTP 409.

Card format: `Text` is the cloze sentence, `Expression` is the base form, and `Translation` is Russian with the answer in `<b>`. `NOTE` holds the base form (when it differs), the optional [details](#grammar-and-word-notes-details) and the source line.

Tags added to every note: `auto`, `src::kindle|zotero|sheets`, and `book::<title-slug>` for Kindle and Zotero.

## CLI

Build once (`cargo build --release --manifest-path server/Cargo.toml`, binary at `server/target/release/anki-cloze`) or prefix commands with `cargo run --manifest-path server/Cargo.toml --`:

```bash
anki-cloze serve [--host 127.0.0.1] [--port 8000]   # HTTP API for the UI
anki-cloze inspect readwise|zotero|sheets [--limit 10] [--save file.json]
anki-cloze inspect tts [--voices Kore,Puck]   # speech models, format check, voice samples
anki-cloze backup
anki-cloze restore <backup-file>     # backs up the current DB first
```

`inspect` prints raw, unfiltered items. Sanitize anything you save before committing it as a test fixture under `server/tests/`.

The Reverso source (cookie login, the `reverso-connect` / `reverso-cookie` commands, `inspect reverso`) and its Playwright dependency were not carried over to the Rust backend. A leftover `[reverso]` section in `config.toml` is ignored.

## Backups

The database (`data/anki-cloze.db`) is backed up automatically before every Sync, Push and export, as a consistent SQLite snapshot (`VACUUM INTO`). The last 20 are kept in `store.backup_dir`. Point that at a synced or off-device folder. Your cards live in Anki, so losing the database loses review state and duplicate history, not cards.

## Configuration reference

`config.toml` sections: `[store]`, `[sync]`, `[readwise]`, `[zotero]`, `[gsheets]` and `[gsheets.sheets]`, `[generator]`, `[anki]` and `[anki.decks]`, `[tts]` and `[tts.languages.*]`, `[details.languages.*]`, `[apkg]`, `[lang]`. Every key has a comment or a sensible default. Secrets never go in it.

## Troubleshooting

| Symptom | Fix |
|---|---|
| OpenRouter: `HTTP 404 No endpoints found` | The model doesn't support structured outputs. Pick another ID in `generator.model`. |
| OpenRouter: `OPENROUTER_API_KEY not set` | Set it in `.env` and restart. |
| Readwise down | Check `READWISE_TOKEN`. |
| Readwise syncs nothing | `pink_filter` doesn't match. Re-run `inspect readwise`. |
| Zotero down | Zotero isn't running, or the "allow other applications" setting is off. |
| Zotero syncs nothing | No annotations of the configured `annotation_type` (and `color`). Run `inspect zotero` to see what you have. |
| Google down | See the status messages in step 4. |
| AnkiConnect down | Anki isn't running, or AnkiConnect isn't installed. |
| AnkiConnect: fields mismatch or deck missing | See step 5. |
| `add a field named Audio …` | See [Audio (TTS)](#audio-tts). |
| Card `failed` with `audio missing: …` | Click **Regenerate audio**, then Push again. |
| `OpenRouter TTS failed: HTTP 400 …` | Wrong `tts.model` or `voice`. Run `inspect tts`. |
| Config change has no effect | Restart `npm run dev`. |

## Extending

Sources (`server/src/sources/`), the generator (`Generator` trait, `server/src/generator/`) and sinks (`server/src/sinks/`) are separate interfaces, so a new source, LLM provider or output doesn't touch the other layers. The `NOTE` wording lives only in `server/src/generator/note.rs`. See [ADR 0004](docs/adr/0004-backend-in-rust-axum.md) for the Rust port and its library choices.
