# Pinkcards — Glossary

Domain terms used in code, UI and plans. Keep this short; update it when a term is settled.

- **Source note** — one raw item pulled from a source (Readwise highlight, Zotero annotation, Google Sheets row, Reverso favourite). Never written back.
- **Card** — one generated cloze card made from a source note. Statuses: generated → approved → sent/exported; also failed, rejected.
- **Language** — ISO 639-1 code of the card's target language (`pl`, `fr`, `en`). Native language is `ru`.
- **Deck mapping** — which Anki deck receives the cards of a language (`[anki.decks]`). A language with no deck is *unsupported*: its notes are parked until a deck is mapped. Picked per language in Settings from the decks that really exist in Anki.
- **Note type** — the Anki note type all cards use (`anki.note_type`). Global, not per language.
- **Details** — LLM grammar/word notes appended to the card's `NOTE` field. Per-language feature.
- **Audio (TTS)** — spoken sentence with the cloze filled in, generated on Approve. Per-language feature.
- **User setting**: a value editable in the Settings tab and stored in the DB. If it isn't set there, the value from `config.toml` is used. Applies live. See ADR 0001.
- **Job**: a background run of a long action (Sync, Approve, card LLM/TTS actions, Push, Export) with progress and, where allowed, cancel. See ADR 0002.
- **Prompt**: an editable system-prompt text: card prompt, details rules, notes prompt. The output schema and the user-message builder are code, not prompts.
- **Voice instruction**: a per-language style direction for TTS (pace, accent). It is never spoken.
