"""Live user settings accessor (ADR 0001).

Reads user-editable values from the SQLite `settings` table at call time, falling back to the
`config.toml` / built-in defaults when not overridden. Call `snapshot()` when starting a
background job so an in-flight job keeps the settings it started with.
"""
from __future__ import annotations

from typing import Any

from .config import Settings
from .generator.prompt import (
    DEFAULT_CARD_PROMPT,
    DEFAULT_DETAILS_PROMPT,
    DETAILS_RULES,
    prompt_hash,
    render_prompt,
)
from .store.db import Store

LANGUAGES: tuple[str, ...] = ("en", "pl", "fr")

_LANG_FIELDS: dict[str, str] = {
    "deck": "str_or_null",
    "details": "bool",
    "audio": "bool",
    "voice": "str",
    "voice_instruction": "str",
}

_GLOBAL_FIELDS: dict[str, str] = {
    "generator.model": "non_empty_str",
    "tts.model": "str",
    "prompts.card": "non_empty_str",
    "prompts.details_rules": "non_empty_str",
    "prompts.details": "non_empty_str",
}


def all_keys() -> list[str]:
    keys: list[str] = []
    for lang in LANGUAGES:
        for field in _LANG_FIELDS:
            keys.append(f"languages.{lang}.{field}")
    keys.extend(_GLOBAL_FIELDS.keys())
    return keys


def key_kind(key: str) -> str:
    if key in _GLOBAL_FIELDS:
        return _GLOBAL_FIELDS[key]
    parts = key.split(".")
    if len(parts) == 3 and parts[0] == "languages" and parts[1] in LANGUAGES and parts[2] in _LANG_FIELDS:
        return _LANG_FIELDS[parts[2]]
    raise ValueError(f"unknown setting key: {key!r}")


def validate_setting(key: str, value: Any) -> Any:
    kind = key_kind(key)
    if kind == "bool":
        if not isinstance(value, bool):
            raise ValueError(f"{key} must be a boolean")
        return value
    if kind == "str_or_null":
        if value is None:
            return None
        if not isinstance(value, str):
            raise ValueError(f"{key} must be a string or null")
        v = value.strip()
        return v or None
    if kind == "str":
        if not isinstance(value, str):
            raise ValueError(f"{key} must be a string")
        return value.strip()
    if kind == "non_empty_str":
        if not isinstance(value, str) or not value.strip():
            raise ValueError(f"{key} must be a non-empty string")
        return value if key.startswith("prompts.") else value.strip()
    raise ValueError(f"unknown setting kind for {key!r}")


class UserSettings:
    def __init__(self, base: Settings, store: Store | None = None, overrides: dict[str, Any] | None = None):
        self.base = base
        self._store = store
        self._overrides = overrides

    def _raw_overrides(self) -> dict[str, Any]:
        if self._overrides is not None:
            return dict(self._overrides)
        if self._store is not None:
            return self._store.get_settings()
        return {}

    def snapshot(self) -> UserSettings:
        """Return a frozen copy with the current DB overrides baked in."""
        return UserSettings(self.base, store=None, overrides=self._raw_overrides())

    def default(self, key: str) -> Any:
        key_kind(key)  # validate key
        if key == "generator.model":
            return self.base.generator.model
        if key == "tts.model":
            return self.base.tts.model
        if key == "prompts.card":
            return DEFAULT_CARD_PROMPT
        if key == "prompts.details_rules":
            return DETAILS_RULES
        if key == "prompts.details":
            return DEFAULT_DETAILS_PROMPT
        _, lang, field = key.split(".")
        if field == "deck":
            return self.base.anki.decks.get(lang) or None
        if field == "details":
            cfg = self.base.details.languages.get(lang)
            return bool(cfg and cfg.enabled)
        if field == "audio":
            cfg = self.base.tts.languages.get(lang)
            return bool(cfg and cfg.enabled)
        if field == "voice":
            cfg = self.base.tts.languages.get(lang)
            return cfg.voice if cfg else ""
        if field == "voice_instruction":
            return ""
        raise ValueError(f"unknown setting key: {key!r}")

    def get(self, key: str) -> Any:
        key_kind(key)
        ov = self._raw_overrides()
        if key in ov:
            return ov[key]
        return self.default(key)

    def dump(self) -> dict[str, Any]:
        """Full payload for GET /api/settings: effective values, defaults, overridden keys, languages."""
        ov = self._raw_overrides()
        values: dict[str, Any] = {}
        defaults: dict[str, Any] = {}
        overridden: list[str] = []
        for k in all_keys():
            d = self.default(k)
            defaults[k] = d
            if k in ov:
                values[k] = ov[k]
                overridden.append(k)
            else:
                values[k] = d
        return {
            "languages": list(LANGUAGES),
            "values": values,
            "defaults": defaults,
            "overridden": overridden,
        }

    # ---- typed accessors (live) ----
    def deck(self, lang: str | None) -> str | None:
        if not lang:
            return None
        if lang in LANGUAGES:
            return self.get(f"languages.{lang}.deck")
        return self.base.anki.decks.get(lang) or None

    def decks(self) -> dict[str, str]:
        langs = set(LANGUAGES) | set(self.base.anki.decks.keys())
        out: dict[str, str] = {}
        for lang in sorted(langs):
            d = self.deck(lang)
            if d:
                out[lang] = d
        return out

    @property
    def supported_languages(self) -> set[str]:
        return set(self.decks().keys())

    def details_enabled(self, lang: str | None) -> bool:
        if not lang:
            return False
        if lang in LANGUAGES:
            return bool(self.get(f"languages.{lang}.details"))
        return self.base.details_enabled(lang)

    @property
    def details_languages(self) -> list[str]:
        langs = set(LANGUAGES) | set(self.base.details.languages.keys())
        return sorted(l for l in langs if self.details_enabled(l))

    @property
    def tts_model(self) -> str:
        return self.get("tts.model")

    def tts_audio_on(self, lang: str | None) -> bool:
        if not lang:
            return False
        if lang in LANGUAGES:
            return bool(self.get(f"languages.{lang}.audio"))
        cfg = self.base.tts.languages.get(lang)
        return bool(cfg and cfg.enabled)

    def tts_voice(self, lang: str | None) -> str:
        if not lang:
            return ""
        if lang in LANGUAGES:
            return self.get(f"languages.{lang}.voice") or ""
        cfg = self.base.tts.languages.get(lang)
        return cfg.voice if cfg else ""

    def tts_voice_instruction(self, lang: str | None) -> str:
        if not lang or lang not in LANGUAGES:
            return ""
        return self.get(f"languages.{lang}.voice_instruction") or ""

    def tts_enabled(self, lang: str | None) -> bool:
        """Audio is generated only if the language is enabled AND a model and a voice are configured."""
        return bool(self.tts_audio_on(lang) and self.tts_model and self.tts_voice(lang))

    @property
    def generator_model(self) -> str:
        return self.get("generator.model")

    @property
    def card_system_prompt(self) -> str:
        return render_prompt(self.get("prompts.card"), self.get("prompts.details_rules"))

    @property
    def details_system_prompt(self) -> str:
        return render_prompt(self.get("prompts.details"), self.get("prompts.details_rules"))

    @property
    def prompt_version(self) -> str:
        return prompt_hash(self.card_system_prompt, self.details_system_prompt)
