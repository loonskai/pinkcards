from __future__ import annotations

from contextlib import asynccontextmanager
from pathlib import Path

from fastapi import Body, FastAPI, HTTPException
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse

from .config import load_settings
from .generator.openrouter import OpenRouterGenerator
from .generator.validate import validate_card
from .jobs import JobConflictError, JobRegistry
from .models import CardKind, CardStatus
from .service import Service
from .sinks.ankiconnect import AnkiConnect, AnkiConnectError
from .sources.gsheets import GsheetsSource
from .sources.readwise import ReadwiseSource
from .sources.zotero import ZoteroSource
from .status import collect_status
from .store.db import Store, connect
from .tts.openrouter import OpenRouterTTS
from .user_settings import UserSettings


def build_service() -> Service:
    s = load_settings()
    store = Store(connect(s.db_path))
    us = UserSettings(s, store)
    sources = {"readwise": ReadwiseSource(s), "zotero": ZoteroSource(s), "gsheets": GsheetsSource(s)}
    return Service(
        s, store, sources,
        OpenRouterGenerator(s, user_settings=us),
        AnkiConnect(s, user_settings=us),
        OpenRouterTTS(s, user_settings=us),
        user_settings=us,
    )


svc: Service = None  # type: ignore
jobs: JobRegistry = JobRegistry()


@asynccontextmanager
async def lifespan(app: FastAPI):
    global svc, jobs
    svc = build_service()
    jobs = JobRegistry()
    yield


app = FastAPI(title="anki-cloze", lifespan=lifespan)
app.add_middleware(CORSMiddleware, allow_origins=["http://localhost:5173", "http://127.0.0.1:5173"],
                   allow_methods=["*"], allow_headers=["*"])


def _card(c: dict) -> dict:
    c["validation_errors"] = validate_card(c) if c.get("text") else ["no content"]
    c["details_enabled"] = svc.us.details_enabled(c.get("language"))
    c["details_stale"] = bool(c.get("details_stale"))
    c["audio_enabled"] = svc.us.tts_enabled(c.get("language"))
    c["audio_url"] = f"/api/cards/{c['id']}/audio" \
        if c.get("audio_file") and svc.audio_path(c["audio_file"]).is_file() else None
    c["flagged"] = bool(c.get("already_known")) or c.get("language_confidence") == "low"
    return c


def _need_card(card_id: int) -> dict:
    c = svc.store.get_card(card_id)
    if not c:
        raise HTTPException(404, "card not found")
    return c


def _start_job(kind: str, fn, *, card_id: int | None = None, initial_phase: str = "Starting") -> dict:
    try:
        j = jobs.start(kind, fn, card_id=card_id, initial_phase=initial_phase)
    except JobConflictError as e:
        raise HTTPException(409, str(e))
    return {"job_id": j.id}


# Handlers are sync `def`, so FastAPI runs them in a threadpool; serialise store access via Store's lock.

@app.get("/api/status")
def status():
    return collect_status(svc.s, svc.sources, svc.gen, svc.anki, svc.tts)


# ---- settings (ADR 0001) ----

@app.get("/api/settings")
def get_settings():
    return svc.us.dump()


@app.patch("/api/settings")
def patch_settings(patch: dict = Body(...)):
    try:
        return svc.update_settings(patch)
    except ValueError as e:
        raise HTTPException(400, str(e))


@app.delete("/api/settings/{key:path}")
def delete_setting(key: str):
    try:
        return svc.reset_setting(key)
    except ValueError as e:
        raise HTTPException(400, str(e))


@app.get("/api/anki/decks")
def anki_decks():
    if not svc.anki:
        return {"available": False, "decks": [], "reason": "AnkiConnect not configured"}
    try:
        return {"available": True, "decks": svc.anki.deck_names(), "reason": None}
    except AnkiConnectError as e:
        return {"available": False, "decks": [], "reason": str(e)}


@app.get("/api/tts/voices")
def tts_voices(model: str | None = None):
    if not svc.tts or not hasattr(svc.tts, "voices_for_model"):
        return {"available": False, "model": model or "", "voices": [], "reason": "TTS client not configured"}
    try:
        res = svc.tts.voices_for_model(model)
        return {"available": True, **res, "reason": None}
    except ValueError as e:
        return {"available": False, "model": model or svc.us.tts_model, "voices": [], "reason": str(e)}


@app.post("/api/tts/sample", status_code=202)
def tts_sample(body: dict = Body(...)):
    language = body.get("language")
    voice = body.get("voice")
    instruction = body.get("instruction")
    snap = svc.us.snapshot()
    if not language:
        raise HTTPException(400, "language is required")
    v = (voice if voice is not None else snap.tts_voice(language)).strip()
    if not snap.tts_model or not v:
        raise HTTPException(409, f"TTS model and voice must be configured for {language!r}")
    return _start_job(
        "tts_sample",
        lambda h: svc.generate_tts_sample(
            language, voice=voice, instruction=instruction,
            progress=h.progress, cancelled=h.is_cancelled, us=snap,
        ),
        initial_phase="Generating sample",
    )


@app.get("/api/tts/samples/{filename}")
def get_tts_sample(filename: str):
    path = svc.s.audio_dir / "_samples" / Path(filename).name
    if not path.is_file():
        raise HTTPException(404, "sample not found")
    return FileResponse(path, media_type="audio/mpeg")


# ---- jobs (ADR 0002) ----

@app.get("/api/jobs")
def list_jobs(active: bool = True):
    return jobs.list_active() if active else []


@app.get("/api/jobs/{job_id}")
def get_job(job_id: str):
    j = jobs.get(job_id)
    if not j:
        raise HTTPException(404, "job not found")
    return j


@app.post("/api/jobs/{job_id}/cancel")
def cancel_job(job_id: str):
    try:
        return jobs.cancel(job_id)
    except KeyError:
        raise HTTPException(404, "job not found")
    except ValueError as e:
        raise HTTPException(409, str(e))


# ---- long-running actions (202 + {job_id}) ----

@app.post("/api/sync", status_code=202)
def sync():
    st = collect_status(svc.s, svc.sources, svc.gen, svc.anki, svc.tts)
    if not st["sync"]["enabled"]:
        raise HTTPException(409, st["sync"]["reason"])
    snap = svc.us.snapshot()
    return _start_job(
        "sync",
        lambda h: svc.sync(progress=h.progress, cancelled=h.is_cancelled, us=snap),
        initial_phase="Fetching sources",
    )


@app.get("/api/cards")
def cards(status: str | None = None, language: str | None = None, flagged: bool = False):
    items = [_card(c) for c in svc.store.list_cards(status, language)]
    if flagged:
        items = [c for c in items if c["flagged"]]
    return items


@app.get("/api/notes/unsupported")
def unsupported():
    return svc.store.list_notes("unsupported")


@app.patch("/api/cards/{card_id}")
def edit(card_id: int, fields: dict = Body(...)):
    _need_card(card_id)
    return _card(svc.edit(card_id, **fields))


@app.post("/api/cards/approve", status_code=202)
def approve(ids: list[int] = Body(..., embed=True)):
    snap = svc.us.snapshot()
    return _start_job(
        "approve",
        lambda h: svc.approve(ids, progress=h.progress, cancelled=h.is_cancelled, us=snap),
        initial_phase="Approving",
    )


@app.post("/api/cards/{card_id}/reject")
def reject(card_id: int):
    _need_card(card_id); svc.reject(card_id); return {"ok": True}


@app.post("/api/cards/{card_id}/unreject")
def unreject(card_id: int):
    _need_card(card_id); svc.unreject(card_id); return {"ok": True}


@app.post("/api/cards/{card_id}/regenerate", status_code=202)
def regenerate(card_id: int, instruction: str | None = Body(None, embed=True)):
    _need_card(card_id)
    snap = svc.us.snapshot()
    def _work(h):
        c = svc.regenerate(card_id, instruction, progress=h.progress, cancelled=h.is_cancelled, us=snap)
        return _card(c) if c is not None else None
    return _start_job("regenerate", _work, card_id=card_id, initial_phase="Regenerating")


@app.post("/api/cards/{card_id}/language", status_code=202)
def change_language(card_id: int, language: str = Body(..., embed=True)):
    _need_card(card_id)
    snap = svc.us.snapshot()
    def _work(h):
        c = svc.change_language(card_id, language, progress=h.progress, cancelled=h.is_cancelled, us=snap)
        return _card(c) if c is not None else None
    return _start_job("change_language", _work, card_id=card_id, initial_phase="Changing language")


@app.post("/api/cards/{card_id}/another-meaning", status_code=202)
def another_meaning(card_id: int):
    _need_card(card_id)
    snap = svc.us.snapshot()
    def _work(h):
        c = svc.add_child(card_id, CardKind.ANOTHER_MEANING, progress=h.progress, cancelled=h.is_cancelled, us=snap)
        return _card(c) if c is not None else None
    return _start_job("another_meaning", _work, card_id=card_id, initial_phase="Generating meaning")


@app.post("/api/cards/{card_id}/new-form", status_code=202)
def new_form(card_id: int):
    _need_card(card_id)
    snap = svc.us.snapshot()
    def _work(h):
        c = svc.add_child(card_id, CardKind.NEW_FORM, progress=h.progress, cancelled=h.is_cancelled, us=snap)
        return _card(c) if c is not None else None
    return _start_job("new_form", _work, card_id=card_id, initial_phase="Generating form")


@app.get("/api/cards/{card_id}/audio")
def card_audio(card_id: int):
    c = _need_card(card_id)
    if not c.get("audio_file") or not svc.audio_path(c["audio_file"]).is_file():
        raise HTTPException(404, "no audio")
    return FileResponse(svc.audio_path(c["audio_file"]), media_type="audio/mpeg")


@app.post("/api/cards/{card_id}/regenerate-audio", status_code=202)
def regenerate_audio(card_id: int):
    c = _need_card(card_id)
    snap = svc.us.snapshot()
    ok_status = c["status"] in (CardStatus.APPROVED, CardStatus.SENT, CardStatus.EXPORTED) or \
        (c["status"] == CardStatus.FAILED and c.get("text") and not validate_card(c))
    if not ok_status:
        raise HTTPException(409, "audio can only be regenerated for approved, failed, exported or sent cards")
    if not snap.tts_enabled(c.get("language")):
        raise HTTPException(409, f"audio is not enabled for language {c.get('language')!r}")
    def _work(h):
        r = svc.regenerate_audio(card_id, progress=h.progress, cancelled=h.is_cancelled, us=snap)
        return {**_card(r["card"]), "anki": r["anki"]} if r is not None else None
    return _start_job("regenerate_audio", _work, card_id=card_id, initial_phase="Generating audio")


@app.post("/api/cards/{card_id}/regenerate-details", status_code=202)
def regenerate_details(card_id: int):
    c = _need_card(card_id)
    snap = svc.us.snapshot()
    ok_status = c["status"] in (CardStatus.GENERATED, CardStatus.APPROVED, CardStatus.SENT, CardStatus.EXPORTED) or \
        (c["status"] == CardStatus.FAILED and c.get("text") and not validate_card(c))
    if not ok_status:
        raise HTTPException(409, "notes can only be regenerated for generated, approved, failed, exported or sent cards")
    if not snap.details_enabled(c.get("language")):
        raise HTTPException(409, f"details are not enabled for language {c.get('language')!r}")
    def _work(h):
        r = svc.regenerate_details(card_id, progress=h.progress, cancelled=h.is_cancelled, us=snap)
        return {**_card(r["card"]), "anki": r["anki"], "details_error": r.get("error")} if r is not None else None
    return _start_job("regenerate_details", _work, card_id=card_id, initial_phase="Regenerating notes")


@app.post("/api/cards/{card_id}/resend-to-anki")
def resend_to_anki(card_id: int):
    _need_card(card_id)
    try:
        r = svc.resend_to_anki(card_id)
    except ValueError as e:
        raise HTTPException(409, str(e))
    return {**_card(r["card"]), "anki": r["anki"]}


@app.post("/api/push", status_code=202)
def push():
    if not svc.anki:
        raise HTTPException(409, "AnkiConnect not configured")
    problems = svc.anki.check()
    if problems:
        raise HTTPException(409, "; ".join(problems))
    snap = svc.us.snapshot()
    return _start_job(
        "push",
        lambda h: svc.push(progress=h.progress, us=snap),
        initial_phase="Checking Anki",
    )


@app.post("/api/export", status_code=202)
def export():
    if not svc.anki:
        raise HTTPException(409, "templates need AnkiConnect once")
    snap = svc.us.snapshot()
    return _start_job(
        "export",
        lambda h: svc.export_apkg(progress=h.progress, us=snap),
        initial_phase="Reading Anki templates",
    )


@app.post("/api/export/confirm")
def confirm_export():
    return {"confirmed": svc.confirm_exported()}
