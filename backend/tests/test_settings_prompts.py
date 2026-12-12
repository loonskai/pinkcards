import json
import sqlite3

import httpx
import pytest

from app.config import Settings
from app.generator.base import GenerationRequest
from app.generator.openrouter import OpenRouterGenerator
from app.generator.prompt import DETAILS_SYSTEM, SYSTEM_V1, SYSTEM_V2
from app.models import CardStatus, SourceNote
from app.service import Service
from app.sinks.ankiconnect import AnkiConnect
from app.store.db import MIGRATIONS, Store, connect
from app.tts.base import audio_filename, text_hash
from app.tts.openrouter import OpenRouterTTS
from app.user_settings import UserSettings

from .test_anki_openrouter import GOOD, FakeAnki
from .test_service import FakeGen, FakeSource
from .test_tts import MP3


@pytest.fixture
def ssettings(tmp_path):
    return Settings(
        root=tmp_path,
        store={"db_path": str(tmp_path / "s.db"), "backup_dir": str(tmp_path / "bk"), "backup_keep": 3},
        generator={"model": "test/gen-model"},
        anki={"decks": {"pl": "Polish", "fr": "French", "en": "English"}},
        tts={"model": "google/test-tts", "audio_dir": str(tmp_path / "audio"),
             "languages": {"fr": {"enabled": True, "voice": "Kore"}, "pl": {"enabled": False}, "en": {"enabled": False}}},
        details={"languages": {"fr": {"enabled": True}, "pl": {"enabled": False}, "en": {"enabled": False}}},
        openrouter_api_key="k",
    )


@pytest.fixture
def sstore(ssettings):
    return Store(connect(ssettings.db_path))


# ---------- settings fallback, override, reset ----------

def test_settings_fallback_override_and_reset(ssettings, sstore):
    us = UserSettings(ssettings, sstore)
    svc = Service(ssettings, sstore, {}, FakeGen(), user_settings=us)

    # Defaults come from config.toml (Settings)
    d = us.dump()
    assert d["values"]["languages.fr.deck"] == "French"
    assert d["values"]["languages.fr.details"] is True
    assert d["values"]["languages.pl.audio"] is False
    assert d["values"]["languages.fr.voice"] == "Kore"
    assert d["values"]["languages.fr.voice_instruction"] == ""
    assert d["values"]["generator.model"] == "test/gen-model"
    assert d["overridden"] == []

    # Override applies live without restart
    svc.update_settings({"languages.pl.details": True, "languages.fr.voice_instruction": "Speak slowly"})
    assert us.details_enabled("pl") is True
    assert us.tts_voice_instruction("fr") == "Speak slowly"
    assert set(us.dump()["overridden"]) == {"languages.pl.details", "languages.fr.voice_instruction"}

    # Reset restores default
    svc.reset_setting("languages.pl.details")
    assert us.details_enabled("pl") is False
    assert us.dump()["overridden"] == ["languages.fr.voice_instruction"]

    # Events logged
    evs = [r[0] for r in sstore.conn.execute("SELECT event FROM events WHERE entity='setting' ORDER BY id").fetchall()]
    assert evs == ["updated", "updated", "reset"]


def test_settings_validation_rejects_bad_keys_and_types(ssettings, sstore):
    svc = Service(ssettings, sstore, {}, FakeGen())
    with pytest.raises(ValueError, match="unknown setting"):
        svc.update_settings({"languages.de.deck": "German"})
    with pytest.raises(ValueError, match="boolean"):
        svc.update_settings({"languages.fr.details": "yes"})
    with pytest.raises(ValueError, match="non-empty"):
        svc.update_settings({"prompts.card": "   "})


def test_model_validation_against_openrouter_api(ssettings, sstore):
    us = UserSettings(ssettings, sstore)
    gen_models = {"data": [
        {"id": "ok/model", "supported_parameters": ["structured_outputs", "response_format"]},
        {"id": "no-so/model", "supported_parameters": ["temperature"]},
    ]}
    tts_models = {"data": [
        {"id": "google/new-tts", "supported_voices": ["Kore", "Puck"]},
    ]}
    gen = OpenRouterGenerator(ssettings, httpx.Client(transport=httpx.MockTransport(
        lambda r: httpx.Response(200, json=gen_models))), user_settings=us)
    tts = OpenRouterTTS(ssettings, httpx.Client(transport=httpx.MockTransport(
        lambda r: httpx.Response(200, json=tts_models))), user_settings=us)
    svc = Service(ssettings, sstore, {}, gen, tts=tts, user_settings=us)

    with pytest.raises(ValueError, match="not found"):
        svc.update_settings({"generator.model": "missing/model"})
    with pytest.raises(ValueError, match="structured outputs"):
        svc.update_settings({"generator.model": "no-so/model"})
    svc.update_settings({"generator.model": "ok/model"})
    assert us.generator_model == "ok/model"

    with pytest.raises(ValueError, match="not an OpenRouter speech model"):
        svc.update_settings({"tts.model": "bad/tts"})
    svc.update_settings({"tts.model": "google/new-tts"})
    assert us.tts_model == "google/new-tts"
    assert tts.voices_for_model() == {"model": "google/new-tts", "voices": ["Kore", "Puck"]}


# ---------- deck change semantics ----------

def test_deck_change_updates_unsent_cards_only(ssettings, sstore):
    us = UserSettings(ssettings, sstore)
    notes = [
        SourceNote(source="gsheets", source_id="S:1", text="a", language_hint="fr"),
        SourceNote(source="gsheets", source_id="S:2", text="b", language_hint="fr"),
        SourceNote(source="gsheets", source_id="S:3", text="c", language_hint="fr"),
    ]
    svc = Service(ssettings, sstore, {"gsheets": FakeSource(notes)}, FakeGen(), user_settings=us)
    svc.sync()
    c1, c2, c3 = sstore.list_cards(language="fr")
    sstore.update_card(c2["id"], status=CardStatus.APPROVED)
    sstore.update_card(c3["id"], status=CardStatus.SENT)

    # Change French deck -> generated & approved follow, sent stays untouched
    svc.update_settings({"languages.fr.deck": "French New"})
    assert sstore.get_card(c1["id"])["deck"] == "French New"
    assert sstore.get_card(c2["id"])["deck"] == "French New"
    assert sstore.get_card(c3["id"])["deck"] == "French"

    # Deck -> None: unsent cards lose deck and cannot be approved
    svc.update_settings({"languages.fr.deck": None})
    assert sstore.get_card(c1["id"])["deck"] is None
    assert sstore.get_card(c3["id"])["deck"] == "French"
    res = svc.approve([c1["id"]])
    assert res["approved"] == [] and res["refused"][c1["id"]] == "no deck for language"

    # New note for unsupported language is parked as unsupported
    sstore.upsert_source_notes([SourceNote(source="gsheets", source_id="S:4", text="d", language_hint="fr")])
    r = svc.sync()
    assert r["unsupported"] == 1
    assert sstore.get_source_note("gsheets:S:4")["status"] == "unsupported"

    # Restoring deck requeues unsupported note on next sync
    svc.reset_setting("languages.fr.deck")
    assert sstore.get_card(c1["id"])["deck"] == "French"
    r2 = svc.sync()
    assert r2["generated"] == 1


# ---------- editable prompts & byte-identical defaults ----------

def test_default_prompts_are_byte_identical_to_legacy(ssettings, sstore):
    us = UserSettings(ssettings, sstore)
    assert us.card_system_prompt == SYSTEM_V1
    assert us.card_system_prompt == SYSTEM_V2
    assert us.details_system_prompt == DETAILS_SYSTEM
    assert len(us.prompt_version) == 8


def test_edited_prompt_sent_to_openrouter_and_changes_prompt_version(ssettings, sstore):
    us = UserSettings(ssettings, sstore)
    sent = []

    def handler(req):
        sent.append(json.loads(req.content))
        return httpx.Response(200, json={"choices": [{"message": {"content": json.dumps(GOOD)}}]})

    gen = OpenRouterGenerator(ssettings, httpx.Client(transport=httpx.MockTransport(handler)), user_settings=us)
    svc = Service(ssettings, sstore, {"gsheets": FakeSource([
        SourceNote(source="gsheets", source_id="S:1", text="dom", language_hint="pl")
    ])}, gen, user_settings=us)

    default_ver = us.prompt_version
    svc.update_settings({"prompts.card": "CUSTOM CARD PROMPT\n{details_rules}"})
    new_ver = us.prompt_version
    assert new_ver != default_ver

    svc.sync()
    assert sent[0]["messages"][0]["content"].startswith("CUSTOM CARD PROMPT\n")
    card = sstore.list_cards()[0]
    assert card["prompt_version"] == new_ver


# ---------- voice instructions & audio hash ----------

def test_voice_instruction_sent_in_api_and_invalidates_hash(ssettings, sstore):
    us = UserSettings(ssettings, sstore)
    sent = []

    def handler(req):
        sent.append(json.loads(req.content))
        return httpx.Response(200, content=MP3, headers={"content-type": "audio/mpeg"})

    ssettings.tts.model = "other/tts"
    tts = OpenRouterTTS(ssettings, httpx.Client(transport=httpx.MockTransport(handler)), user_settings=us)
    svc = Service(ssettings, sstore, {"gsheets": FakeSource([
        SourceNote(source="gsheets", source_id="S:1", text="a", language_hint="fr")
    ])}, FakeGen(), tts=tts, user_settings=us)
    svc.sync()
    cid = sstore.list_cards()[0]["id"]

    # Default empty instruction: no `instructions` field sent, legacy hash matches
    svc.approve([cid])
    assert "instructions" not in sent[0]
    c1 = sstore.get_card(cid)
    assert c1["audio_text_hash"] == text_hash(c1["text"])
    assert svc.audio_valid(c1)

    # Set voice instruction -> old audio is invalidated for regeneration, new call sends `instructions`
    svc.update_settings({"languages.fr.voice_instruction": "Read slowly, Parisian accent"})
    assert not svc.audio_valid(sstore.get_card(cid))
    r = svc.regenerate_audio(cid)
    assert sent[1]["instructions"] == "Read slowly, Parisian accent"
    c2 = r["card"]
    assert c2["audio_file"] != c1["audio_file"]
    assert c2["audio_text_hash"] == text_hash(c2["text"], "Read slowly, Parisian accent")
    assert c2["audio_file"] == audio_filename(cid, c2["audio_text_hash"])
    assert svc.audio_valid(c2)


# ---------- migration 004 ----------

def test_migration_004_preserves_data(tmp_path):
    path = tmp_path / "m4.db"
    conn = sqlite3.connect(path)
    for n in ("001_init.sql", "002_audio.sql", "003_details.sql"):
        conn.executescript((MIGRATIONS / n).read_text("utf-8"))
    conn.execute("PRAGMA user_version=3")
    conn.execute("INSERT INTO source_notes(id,source,source_id,text,fetched_at) VALUES('s:1','s','1','t','now')")
    conn.execute("INSERT INTO cards(source_note_id,language,text,expression,status,prompt_version,created_at,updated_at)"
                 " VALUES('s:1','fr','Il {{c1::mange}}','manger','sent','v2','now','now')")
    conn.commit(); conn.close()

    c = connect(path)
    assert c.execute("PRAGMA user_version").fetchone()[0] >= 4
    row = dict(c.execute("SELECT * FROM cards").fetchone())
    assert row["prompt_version"] == "v2"  # old prompt_version stays readable
    st = Store(c)
    st.set_setting("languages.fr.details", False)
    assert st.get_settings() == {"languages.fr.details": False}
    c.close()


# ---------- AnkiConnect uses live deck mapping ----------

def test_ankiconnect_check_uses_live_deck_mapping(ssettings, sstore):
    us = UserSettings(ssettings, sstore)
    fake = FakeAnki(decks=("Polish", "English", "French Live"))
    anki = AnkiConnect(ssettings, httpx.Client(transport=httpx.MockTransport(fake.handler)), user_settings=us)

    # Default config expects "French", which isn't in Anki
    assert any("French" in p for p in anki.check())
    # Live DB override fixes it immediately
    sstore.set_setting("languages.fr.deck", "French Live")
    assert anki.check() == []
    assert anki.deck_names() == ["English", "French Live", "Polish"]
