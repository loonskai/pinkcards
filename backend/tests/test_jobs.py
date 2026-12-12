import threading
import time

import httpx
import pytest
from fastapi.testclient import TestClient

from app import api
from app.config import Settings
from app.generator.base import Generator
from app.jobs import JobConflictError, JobRegistry
from app.models import CardKind, Details, GeneratedCard, Grammar, SourceNote
from app.service import Service
from app.sinks.ankiconnect import AnkiConnect
from app.store.db import Store, connect
from app.tts.base import TTS
from app.user_settings import UserSettings

from .test_anki_openrouter import FakeAnki
from .test_service import FakeSource
from .test_tts import MP3


class BlockingGen(Generator):
    """Generator that signals when a call starts and waits on an event so tests can trigger cancel deterministically."""

    model, prompt_version = "blocking", "abcd1234"

    def __init__(self):
        self.calls: list[str] = []
        self.entered = threading.Event()
        self.release = threading.Event()
        self.count = 0

    def health(self):
        return True, "ok"

    def generate(self, req):
        self.calls.append(req.text)
        self.count += 1
        self.entered.set()
        self.release.wait(timeout=5)
        form = f"form{self.count}"
        return GeneratedCard(
            language=req.language_hint or req.force_language or "fr",
            language_confidence="high", language_reason="r",
            expression=req.text, form_used=form, is_base_form=False,
            grammar=Grammar(), text=f"Il {{{{c1::{form}}}}}.",
            translation="Он <b>сделал</b>.", hint="", meaning_gloss_ru="знач",
        )

    def generate_details(self, card):
        self.entered.set()
        self.release.wait(timeout=5)
        return Details.model_validate({
            "contractions": [{"form": "qu'il", "parts": "que + il"}],
            "words": [], "construction": None, "etymology": None,
        })


class BlockingTTS(TTS):
    model = "blocking-tts"

    def __init__(self):
        self.calls = []
        self.entered = threading.Event()
        self.release = threading.Event()

    def health(self):
        return True, "ok"

    def synthesize(self, text, language, voice=None, instruction=None):
        self.calls.append((text, language, voice, instruction))
        self.entered.set()
        self.release.wait(timeout=5)
        return MP3 + str(len(self.calls)).encode()


@pytest.fixture
def jsettings(tmp_path):
    return Settings(
        root=tmp_path,
        store={"db_path": str(tmp_path / "j.db"), "backup_dir": str(tmp_path / "bk"), "backup_keep": 3},
        generator={"model": "test/model"},
        anki={"decks": {"pl": "Polish", "fr": "French", "en": "English"}},
        tts={"model": "google/test-tts", "audio_dir": str(tmp_path / "audio"),
             "languages": {"fr": {"enabled": True, "voice": "Kore"}, "pl": {"enabled": False}, "en": {"enabled": False}}},
        details={"languages": {"fr": {"enabled": True}}},
        openrouter_api_key="k",
    )


@pytest.fixture
def jstore(jsettings):
    return Store(connect(jsettings.db_path))


# ---------- Sync cancel: keeps in-flight item, stops before next ----------

def test_sync_cancel_keeps_inflight_and_leaves_rest_pending(jsettings, jstore):
    notes = [
        SourceNote(source="gsheets", source_id="S:1", text="mot1", language_hint="fr"),
        SourceNote(source="gsheets", source_id="S:2", text="mot2", language_hint="fr"),
        SourceNote(source="gsheets", source_id="S:3", text="mot3", language_hint="fr"),
    ]
    gen = BlockingGen()
    svc = Service(jsettings, jstore, {"gsheets": FakeSource(notes)}, gen)
    reg = JobRegistry()

    job = reg.start("sync", lambda h: svc.sync(progress=h.progress, cancelled=h.is_cancelled))
    assert gen.entered.wait(timeout=3)
    # Cancel while the first LLM call is in flight
    reg.cancel(job.id)
    gen.release.set()

    done = reg.wait(job.id)
    assert done["status"] == "cancelled"
    assert done["result"]["cancelled"] is True
    assert done["result"]["generated"] == 1
    assert done["result"]["remaining_pending"] == 2
    assert len(jstore.list_cards("generated")) == 1
    assert len(jstore.pending_notes(10)) == 2


# ---------- Approve cancel: keeps already-approved, leaves rest unapproved ----------

def test_approve_cancel_keeps_approved_and_stops_at_next(jsettings, jstore):
    notes = [
        SourceNote(source="gsheets", source_id="S:1", text="mot1", language_hint="fr"),
        SourceNote(source="gsheets", source_id="S:2", text="mot2", language_hint="fr"),
    ]
    gen = BlockingGen(); gen.release.set()
    tts = BlockingTTS()
    svc = Service(jsettings, jstore, {"gsheets": FakeSource(notes)}, gen, tts=tts)
    svc.sync()
    c1, c2 = jstore.list_cards("generated")

    reg = JobRegistry()
    job = reg.start("approve", lambda h: svc.approve([c1["id"], c2["id"]], progress=h.progress, cancelled=h.is_cancelled))
    assert tts.entered.wait(timeout=3)
    reg.cancel(job.id)
    tts.release.set()

    done = reg.wait(job.id)
    assert done["status"] == "cancelled"
    assert done["result"]["cancelled"] is True
    assert done["result"]["approved"] == [c1["id"]]
    assert jstore.get_card(c1["id"])["status"] == "approved"
    assert jstore.get_card(c2["id"])["status"] == "generated"


# ---------- Single-card cancel: discards result, leaves card unchanged ----------

def test_single_card_regenerate_cancel_discards_result(jsettings, jstore):
    gen = BlockingGen(); gen.release.set()
    svc = Service(jsettings, jstore, {"gsheets": FakeSource([
        SourceNote(source="gsheets", source_id="S:1", text="mot1", language_hint="fr")
    ])}, gen)
    svc.sync()
    before = jstore.list_cards()[0]

    gen.entered.clear(); gen.release.clear()
    reg = JobRegistry()
    job = reg.start("regenerate", lambda h: svc.regenerate(before["id"], progress=h.progress, cancelled=h.is_cancelled),
                    card_id=before["id"])
    assert gen.entered.wait(timeout=3)
    reg.cancel(job.id)
    gen.release.set()

    done = reg.wait(job.id)
    assert done["status"] == "cancelled"
    assert done["result"] is None
    after = jstore.get_card(before["id"])
    assert after["text"] == before["text"] and after["form_used"] == before["form_used"]


def test_single_card_audio_cancel_discards_without_writing(jsettings, jstore):
    gen = BlockingGen(); gen.release.set()
    tts = BlockingTTS(); tts.release.set()
    svc = Service(jsettings, jstore, {"gsheets": FakeSource([
        SourceNote(source="gsheets", source_id="S:1", text="mot1", language_hint="fr")
    ])}, gen, tts=tts)
    svc.sync()
    cid = jstore.list_cards()[0]["id"]
    svc.approve([cid])
    before = jstore.get_card(cid)
    before_bytes = svc.audio_path(before["audio_file"]).read_bytes()

    tts.entered.clear(); tts.release.clear()
    reg = JobRegistry()
    job = reg.start("regenerate_audio", lambda h: svc.regenerate_audio(cid, progress=h.progress, cancelled=h.is_cancelled),
                    card_id=cid)
    assert tts.entered.wait(timeout=3)
    reg.cancel(job.id)
    tts.release.set()

    done = reg.wait(job.id)
    assert done["status"] == "cancelled"
    assert done["result"] is None
    assert svc.audio_path(before["audio_file"]).read_bytes() == before_bytes


def test_single_card_add_child_cancel_does_not_insert(jsettings, jstore):
    gen = BlockingGen(); gen.release.set()
    svc = Service(jsettings, jstore, {"gsheets": FakeSource([
        SourceNote(source="gsheets", source_id="S:1", text="mot1", language_hint="fr")
    ])}, gen)
    svc.sync()
    cid = jstore.list_cards()[0]["id"]

    gen.entered.clear(); gen.release.clear()
    reg = JobRegistry()
    job = reg.start("new_form", lambda h: svc.add_child(cid, CardKind.NEW_FORM, progress=h.progress, cancelled=h.is_cancelled),
                    card_id=cid)
    assert gen.entered.wait(timeout=3)
    reg.cancel(job.id)
    gen.release.set()

    done = reg.wait(job.id)
    assert done["status"] == "cancelled"
    assert len(jstore.list_cards()) == 1


# ---------- Concurrency & non-cancellable push/export ----------

def test_concurrency_rules_and_non_cancellable_push():
    reg = JobRegistry()
    gate = threading.Event()
    started = threading.Event()

    def hold(h):
        started.set()
        gate.wait(timeout=5)
        return {"ok": True}

    j1 = reg.start("sync", hold)
    assert started.wait(timeout=3)

    # Sync conflicts with Sync, Approve, Push, Export
    for kind in ("sync", "approve", "push", "export"):
        with pytest.raises(JobConflictError):
            reg.start(kind, hold)

    # Card jobs on different cards can run in parallel, but not two on the same card
    c1 = reg.start("regenerate", hold, card_id=1)
    c2 = reg.start("regenerate", hold, card_id=2)
    with pytest.raises(JobConflictError):
        reg.start("regenerate_audio", hold, card_id=1)

    assert len(reg.list_active()) == 3
    gate.set()
    for j in (j1, c1, c2):
        assert reg.wait(j.id)["status"] == "done"

    # Push is not cancellable
    gate.clear(); started.clear()
    jp = reg.start("push", hold)
    assert started.wait(timeout=3)
    with pytest.raises(ValueError, match="cannot be cancelled"):
        reg.cancel(jp.id)
    gate.set()
    assert reg.wait(jp.id)["status"] == "done"


# ---------- API integration: 202, 409, active jobs, settings endpoints ----------

def test_api_jobs_and_settings_endpoints(jsettings, jstore, monkeypatch):
    gen = BlockingGen(); gen.release.set()
    tts = BlockingTTS(); tts.release.set()
    us = UserSettings(jsettings, jstore)
    fake_anki = FakeAnki()
    anki = AnkiConnect(jsettings, httpx.Client(transport=httpx.MockTransport(fake_anki.handler)), user_settings=us)
    test_svc = Service(jsettings, jstore, {"gsheets": FakeSource([
        SourceNote(source="gsheets", source_id="S:1", text="mot1", language_hint="fr")
    ])}, gen, anki=anki, tts=tts, user_settings=us)
    test_jobs = JobRegistry()

    monkeypatch.setattr(api, "svc", test_svc)
    monkeypatch.setattr(api, "jobs", test_jobs)

    client = TestClient(api.app, raise_server_exceptions=True)

    # Settings GET / PATCH / DELETE
    r = client.get("/api/settings")
    assert r.status_code == 200 and r.json()["values"]["languages.fr.deck"] == "French"
    r = client.patch("/api/settings", json={"languages.fr.details": False})
    assert r.status_code == 200 and r.json()["values"]["languages.fr.details"] is False
    r = client.delete("/api/settings/languages.fr.details")
    assert r.status_code == 200 and r.json()["values"]["languages.fr.details"] is True

    # Anki decks endpoint
    r = client.get("/api/anki/decks")
    assert r.status_code == 200 and r.json()["available"] is True
    assert "French" in r.json()["decks"]

    # Sync returns 202 + job_id, conflict returns 409, active jobs lists running job
    gen.entered.clear(); gen.release.clear()
    r = client.post("/api/sync")
    assert r.status_code == 202
    jid = r.json()["job_id"]
    assert gen.entered.wait(timeout=3)

    assert client.post("/api/sync").status_code == 409
    assert client.post("/api/cards/approve", json={"ids": [1]}).status_code == 409
    active = client.get("/api/jobs?active=true").json()
    assert any(j["id"] == jid for j in active)

    gen.release.set()
    done = test_jobs.wait(jid)
    assert done["status"] == "done" and done["result"]["generated"] == 1

    # TTS sample job
    r = client.post("/api/tts/sample", json={"language": "fr", "voice": "Kore", "instruction": "Slowly"})
    assert r.status_code == 202
    sj = test_jobs.wait(r.json()["job_id"])
    assert sj["status"] == "done" and sj["result"]["url"].startswith("/api/tts/samples/")
    audio_resp = client.get(sj["result"]["url"])
    assert audio_resp.status_code == 200 and audio_resp.content.startswith(MP3)
