# 0003 — Deck change propagation and voice-instruction audio hash

Status: accepted

## Context
Two implementation choices arose while implementing live User settings (ADR 0001) and TTS voice instructions:
1. When a language's **Deck mapping** (`languages.<lang>.deck`) changes in Settings, unsent cards (`generated`, `approved`, `failed`) must follow the new mapping while `sent`/`exported` cards stay untouched.
2. When a language's **Voice instruction** (`languages.<lang>.voice_instruction`) changes, audio regeneration must not silently reuse an old cached file, yet existing audio files generated with no instruction must stay valid.

## Decision
1. **Deck mapping updates unsent cards immediately on save/reset.** When `languages.<lang>.deck` is saved or reset to default, `Store.update_unsent_deck(lang, deck)` updates `cards.deck` for rows with `status IN ('generated', 'approved', 'failed')`. `sent`, `exported`, and `rejected` cards are never modified. `Service.approve()` also checks the live deck mapping as a safeguard and refuses approval with `"no deck for language"` when unmapped.
2. **Audio hash includes non-empty voice instruction.** `text_hash(card_text, instruction="")` hashes `tts_text(card_text)` when `instruction.strip()` is empty (byte-identical to the legacy SHA-1 hash), and hashes `f"{tts_text(card_text)}\n{instruction.strip()}"` when non-empty.

## Consequences
- The card list immediately reflects deck mapping changes (or `"no deck"` when unmapped) without waiting for approve/push.
- Existing audio files with empty voice instructions remain 100% valid after upgrade; setting or changing a voice instruction changes the hash and filename (`pinkcards_<id>_<hash8>.mp3`), preventing stale reuse in both the browser and Anki's media folder.
