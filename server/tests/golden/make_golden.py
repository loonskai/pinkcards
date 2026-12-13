"""Throwaway: run the Python pure functions over a table of inputs and save inputs + outputs as JSON.

Run from the repo root:  uv run --project backend python server/tests/golden/make_golden.py
The Rust golden tests (server/tests/golden.rs) must reproduce every output byte for byte.
This script imports `backend/app`, so it is deleted together with `backend/`.
"""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "backend"))

import genanki  # noqa: E402

from app.dedup import dedup_key, normalize, slugify  # noqa: E402
from app.generator.base import GenerationRequest  # noqa: E402
from app.generator.note import build_note  # noqa: E402
from app.generator.prompt import (  # noqa: E402
    DEFAULT_CARD_PROMPT, DEFAULT_DETAILS_PROMPT, DETAILS_RULES, DETAILS_SYSTEM, SYSTEM_V2,
    build_details_prompt, build_user_prompt, prompt_hash, render_prompt,
)
from app.generator.schema import CARD_JSON_SCHEMA, DETAILS_JSON_SCHEMA  # noqa: E402
from app.generator.validate import validate_card  # noqa: E402
from app.sinks.apkg import ApkgSink  # noqa: E402
from app.tts.base import audio_filename, text_hash, tts_text  # noqa: E402

OUT = Path(__file__).parent

NBSP = "\u00a0"
NNBSP = "\u202f"
COMBINING_E = "e\u0301"  # e + combining acute (NFD)

STRINGS = [
    "", " ", "Hello World", "  Spaced \t out \n text  ",
    "Zażółć gęślą jaźń", "ZAŻÓŁĆ GĘŚLĄ JAŹŃ", "Łódź", "się", "osiągnąć cel",
    "Ça m'est égal", "Où est l'hôtel ?", f"caf{COMBINING_E}", f"CAF{COMBINING_E} CR\u0300ME",
    "Œuvre complète", "coûte que coûte", "l\u2019homme", "ne\u00a0…\u00a0jamais",
    "Привет, мир", "ЁЖИК В ТУМАНЕ", "ёлка", "Съешь же ещё этих мягких французских булок",
    f"a{NBSP}b", f"a{NNBSP}b", "a\u2003b\u3000c", "a\x1cb\x1fc", "a\x85b", "tab\tand\u000bvt\u000cff",
    "Straße", "İstanbul", "ΣΊΣΥΦΟΣ", "Ǆemal", "ﬁnancial ﬂow", "x²", "Ⅻ",
    "<b>bold</b> &amp; <i>it</i>", "Tom &amp; Jerry &lt;3 &nbsp;x&#233;&#x41;", "&copy &notin; &amp",
    "{{c1::mange}} et {{c1::boit}}", "{{c1::ne}} mange {{c1::jamais}} de pain",
    "Il {{c1::a mangé::past}} hier", "{{c1::Zjadłem::past tense}} obiad",
    "line<br>break<br/>and<BR />more", "<p>para</p><div>block</div><li>item</li>",
    "The Book: A Story (2nd ed.) — vol. 1", "  --Leading and trailing--  ", "Émile Zola — Germinal",
    "Достоевский. Преступление и наказание", "日本語のテキスト", "emoji 😀 test",
]

TTS_INPUTS = STRINGS + [
    "Il {{c1::ne}} mange {{c1::jamais::adv}} de pain.",
    "{{c2::two}} and {{c10::ten}}",
    "Ce {{c1::n'est}}&nbsp;pas <b>grave</b>.",
    "Elle a {{c1::mang\u00e9}}<br>une pomme",
    "{{c1::multi\nline}} cloze",
    "unclosed {{c1::cloze",
    None,
]

INSTRUCTIONS = ["", "   ", "Speak slowly", "  Lentement, avec un accent parisien.  ", "Медленно"]


def dump(name: str, data) -> None:
    (OUT / name).write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", "utf-8")


def dedup_cases():
    return [{"input": s, "normalize": normalize(s), "slugify": slugify(s),
             "dedup_key": list(dedup_key("fr", s))} for s in STRINGS]


def tts_cases():
    out = []
    for i, s in enumerate(TTS_INPUTS):
        hashes = {instr: text_hash(s, instr) for instr in INSTRUCTIONS}
        out.append({
            "input": s, "tts_text": tts_text(s),
            "text_hash": [{"instruction": k, "hash": v} for k, v in hashes.items()],
            "audio_filename": {"card_id": i + 1, "file": audio_filename(i + 1, hashes[""])},
        })
    return out


def requests():
    return [
        GenerationRequest(text="pain", source="readwise"),
        GenerationRequest(text="se rendre compte", source="readwise", book_title="L'Étranger", author="Albert Camus",
                          details_languages=["fr"]),
        GenerationRequest(text="osiągnąć", source="zotero", book_title="Lalka", author="Bolesław Prus",
                          zotero_language="pl-PL", instruction="the 'achieve' sense", details_languages=[]),
        GenerationRequest(text="skakać", source="gsheets", language_hint="pl", instruction="jump",
                          excluded_forms=["skacze", "skakał"], lemma="skakać", details_languages=["fr", "pl"]),
        GenerationRequest(text="pain", source="readwise", force_language="en", language_hint="fr",
                          excluded_meanings=["хлеб", "боль"], regen_instruction="Сделай проще",
                          details_languages=None),
        GenerationRequest(text="ёлка  \u00a0", source="gsheets", language_hint="ru", lemma="ёлка",
                          excluded_meanings=["ель"], excluded_forms=["ёлки"], regen_instruction="x"),
    ]


def req_dict(r: GenerationRequest) -> dict:
    return dict(r.__dict__)


DETAILS_CARDS = [
    {"language": "fr", "text": "Il {{c1::faut}} que tu {{c1::viennes}}.", "form_used": "faut viennes",
     "expression": "falloir", "translation": "Тебе <b>нужно</b> прийти."},
    {"language": "pl", "text": "Ce {{c1::n'est::hint}}&nbsp;pas grave", "form_used": "n'est",
     "expression": "être", "translation": None},
    {},
]

CUSTOM_PROMPTS = [
    ("Custom card prompt {details_rules} end", "My rules"),
    ("Card prompt without placeholder\n\n", "Rules A\nRules B"),
    ("Мой промпт", DETAILS_RULES),
]


def prompt_cases():
    return {
        "details_rules": DETAILS_RULES,
        "default_card_prompt": DEFAULT_CARD_PROMPT,
        "default_details_prompt": DEFAULT_DETAILS_PROMPT,
        "card_system": SYSTEM_V2,
        "details_system": DETAILS_SYSTEM,
        "default_prompt_hash": prompt_hash(SYSTEM_V2, DETAILS_SYSTEM),
        "render": [{"template": t, "rules": r, "out": render_prompt(t, r)} for t, r in CUSTOM_PROMPTS],
        "hash": [{"card": a, "details": b, "hash": prompt_hash(a, b)}
                 for a, b in [("", ""), ("a", "b"), ("Привет", "мир"), (SYSTEM_V2, "x")]],
        "user_prompt": [{"request": req_dict(r), "out": build_user_prompt(r)} for r in requests()],
        "details_prompt": [{"card": c, "out": build_details_prompt(c)} for c in DETAILS_CARDS],
    }


def schema_cases():
    return {"card": json.dumps(CARD_JSON_SCHEMA), "details": json.dumps(DETAILS_JSON_SCHEMA)}


VALIDATE = [
    {"text": "Il {{c1::mange}} du pain.", "translation": "Он <b>ест</b> хлеб.", "expression": "manger",
     "form_used": "mange", "is_base_form": False, "language": "fr"},
    {"text": "Il {{c1::ne}} mange {{c1::jamais}}.", "translation": "Он <b>никогда не</b> ест.",
     "expression": "ne ... jamais", "form_used": "ne jamais", "is_base_form": True, "language": "fr"},
    {"text": "Il {{c1::ne}} mange {{c1::jamais}}.", "translation": "x <b>y</b>", "expression": "ne … jamais",
     "form_used": "ne … jamais", "is_base_form": True, "language": "fr"},
    {"text": "no cloze here", "translation": "no bold", "expression": " ", "form_used": "x",
     "is_base_form": False, "language": "FR"},
    {"text": "{{c2::a}} {{c1:: }}", "translation": "<b>\n</b>", "expression": "a", "form_used": "a",
     "is_base_form": False, "language": "pl"},
    {"text": "{{c1::a}} }} extra {{", "translation": "<b>a</b>", "expression": "a", "form_used": "a",
     "is_base_form": False, "language": "en"},
    {"text": "Я {{c1::знаю}}", "translation": "<b>знаю</b>", "expression": "знать", "form_used": "знаю\u00a0",
     "is_base_form": True, "language": "ru"},
    {"text": "{{c1::Ça}} va", "translation": "<b>ok</b>", "expression": "ça", "form_used": "it's \"quoted\"",
     "is_base_form": False, "language": "fra"},
    {"text": "{{c1::l'homme}}", "translation": "<b>ok</b>", "expression": "homme", "form_used": "l'homme",
     "is_base_form": False, "language": None},
    {"text": "{{c1::a}}", "translation": "<b>ok</b>", "expression": "a", "form_used": None,
     "is_base_form": None, "language": "en"},
    {"text": "{{c1::it's}}", "translation": "<b>ok</b>", "expression": "a", "form_used": "it's\\ \"x\"\t\x07\u200b",
     "is_base_form": 0, "language": "en"},
    {},
]


def validate_cases():
    return [{"card": c, "errors": validate_card(c)} for c in VALIDATE]


FULL_DETAILS = {
    "contractions": [{"form": "qu'il", "parts": "que + il"}, {"form": "du", "parts": "de + le"},
                     {"form": " ", "parts": "skip"}],
    "words": [{"form": "faut", "base": "falloir", "note_ru": "безличный"},
              {"form": "problème", "base": "problème", "note_ru": "m."},
              {"form": "Été", "base": "été", "note_ru": ""},
              {"form": "", "base": "seul", "note_ru": "<b>x</b>"},
              {"form": "STRASSE", "base": "straße", "note_ru": ""},
              {"form": "", "base": "", "note_ru": "ignored"}],
    "construction": {"explanation_ru": "после «il faut que» — subjonctif & <présent>."},
    "etymology": {"text_ru": "rendre ← лат. reddere", "confidence": "high"},
}

NOTES = [
    ("manger", False, {"gender": None, "article": None, "aspect_pair": None}, "readwise", "L'Étranger",
     "Albert Camus", "fr", None),
    ("pain", True, {"gender": "m", "article": "le", "aspect_pair": None}, "readwise", "Book", None, "fr", None),
    ("homme", False, {"gender": "m", "article": "l'", "aspect_pair": None}, "zotero", None, None, "fr", None),
    ("eau", True, {"gender": "f", "article": "l'"}, "zotero", "Paper", "Smith, J", "fr", FULL_DETAILS),
    ("osiągnąć cel", False, {"gender": None, "article": None, "aspect_pair": "osiągać / osiągnąć"}, "gsheets",
     None, None, "pl", None),
    ("skakać", False, {"aspect_pair": "  skakać / skoczyć "}, "readwise", None, "Prus", "pl", None),
    ("dom", False, {"gender": "m"}, "gsheets", None, None, "pl", {"contractions": [], "words": [],
                                                                     "construction": None, "etymology": None}),
    ("manger", True, None, "readwise", "", "", "fr", None),
    ("manger", True, None, "gsheets", None, None, "fr",
     {"etymology": {"text_ru": "manducare", "confidence": "medium"}}),
    ("manger", True, None, "other", None, None, "fr",
     {"etymology": {"text_ru": "manducare", "confidence": "low"}, "construction": {"explanation_ru": "  "}}),
    ("la", False, {"article": "la"}, "readwise", "T", "A", "fr", FULL_DETAILS),
]


def note_cases():
    out = []
    for expr, base, grammar, source, title, author, lang, details in NOTES:
        out.append({"expression": expr, "is_base_form": base, "grammar": grammar, "source": source,
                    "book_title": title, "author": author, "language": lang, "details": details,
                    "note": build_note(expr, base, grammar, source, title, author, lang, details)})
    return out


def apkg_cases():
    pairs = [("Il {{c1::mange}} du pain.", "manger"), ("{{c1::Zjadłem}} obiad", "zjeść"),
             ("Я {{c1::знаю}}", "знать"), ("", ""), ("a__b", "c")]
    decks = ["Polish", "French", "English 2", "Français::Vocab", "Русский", ""]
    return {
        "guids": [{"text": t, "expression": e, "guid": genanki.guid_for(t, e)} for t, e in pairs],
        "deck_ids": [{"name": d, "id": ApkgSink._deck_id(d),
                      "check": int(hashlib.sha1(d.encode()).hexdigest()[:8], 16)} for d in decks],
        "model_id": 1660407719467,
    }


if __name__ == "__main__":
    dump("dedup.json", dedup_cases())
    dump("tts.json", tts_cases())
    dump("prompts.json", prompt_cases())
    dump("schemas.json", schema_cases())
    dump("validate.json", validate_cases())
    dump("note.json", note_cases())
    dump("apkg.json", apkg_cases())
    print("golden fixtures written to", OUT)
