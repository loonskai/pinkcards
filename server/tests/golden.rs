//! Golden tests: outputs recorded from the Python backend (`tests/golden/make_golden.py`) must match exactly.

use serde_json::{Map, Value};

use anki_cloze::dedup::{dedup_key, normalize, slugify};
use anki_cloze::generator::GenerationRequest;
use anki_cloze::generator::note::build_note;
use anki_cloze::generator::prompt::{
    DEFAULT_CARD_PROMPT, DEFAULT_DETAILS_PROMPT, DETAILS_RULES, DETAILS_SYSTEM, SYSTEM_V1,
    build_details_prompt, build_user_prompt, prompt_hash, render_prompt,
};
use anki_cloze::generator::schema::{card_json_schema, details_json_schema};
use anki_cloze::generator::validate::validate_card;
use anki_cloze::py::json_dumps;
use anki_cloze::sinks::apkg::{deck_id, guid_for};
use anki_cloze::tts::base::{audio_filename, text_hash, tts_text};

fn load(name: &str) -> Value {
    let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn arr(v: &Value) -> &Vec<Value> {
    v.as_array().expect("array")
}

fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str()
        .unwrap_or_else(|| panic!("{k} is not a string in {v}"))
}

fn opt(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}

fn strs(v: &Value, k: &str) -> Vec<String> {
    v[k].as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

#[test]
fn golden_dedup() {
    for c in arr(&load("dedup.json")) {
        let input = st(c, "input");
        assert_eq!(normalize(input), st(c, "normalize"), "normalize({input:?})");
        assert_eq!(slugify(input), st(c, "slugify"), "slugify({input:?})");
        let (lang, key) = dedup_key("fr", input);
        assert_eq!(lang, c["dedup_key"][0], "dedup_key({input:?})");
        assert_eq!(key, c["dedup_key"][1], "dedup_key({input:?})");
    }
}

#[test]
fn golden_tts() {
    for c in arr(&load("tts.json")) {
        let input = c["input"].as_str();
        assert_eq!(tts_text(input), st(c, "tts_text"), "tts_text({input:?})");
        for h in arr(&c["text_hash"]) {
            let instr = st(h, "instruction");
            assert_eq!(
                text_hash(input, instr),
                st(h, "hash"),
                "text_hash({input:?}, {instr:?})"
            );
        }
        let af = &c["audio_filename"];
        let card_id = af["card_id"].as_i64().expect("card_id");
        assert_eq!(
            audio_filename(card_id, &text_hash(input, "")),
            st(af, "file")
        );
    }
}

#[test]
fn golden_prompts() {
    let p = load("prompts.json");
    assert_eq!(DETAILS_RULES, st(&p, "details_rules"));
    assert_eq!(DEFAULT_CARD_PROMPT, st(&p, "default_card_prompt"));
    assert_eq!(DEFAULT_DETAILS_PROMPT, st(&p, "default_details_prompt"));
    assert_eq!(SYSTEM_V1.as_str(), st(&p, "card_system"));
    assert_eq!(DETAILS_SYSTEM.as_str(), st(&p, "details_system"));
    assert_eq!(
        prompt_hash(&SYSTEM_V1, &DETAILS_SYSTEM),
        st(&p, "default_prompt_hash")
    );
    for c in arr(&p["render"]) {
        assert_eq!(
            render_prompt(st(c, "template"), st(c, "rules")),
            st(c, "out")
        );
    }
    for c in arr(&p["hash"]) {
        assert_eq!(prompt_hash(st(c, "card"), st(c, "details")), st(c, "hash"));
    }
    for c in arr(&p["user_prompt"]) {
        let r = &c["request"];
        let req = GenerationRequest {
            text: st(r, "text").into(),
            source: st(r, "source").into(),
            book_title: opt(r, "book_title"),
            author: opt(r, "author"),
            zotero_language: opt(r, "zotero_language"),
            language_hint: opt(r, "language_hint"),
            instruction: opt(r, "instruction"),
            excluded_meanings: strs(r, "excluded_meanings"),
            excluded_forms: strs(r, "excluded_forms"),
            regen_instruction: opt(r, "regen_instruction"),
            force_language: opt(r, "force_language"),
            lemma: opt(r, "lemma"),
            details_languages: r["details_languages"]
                .as_array()
                .map(|_| strs(r, "details_languages")),
        };
        assert_eq!(
            build_user_prompt(&req),
            st(c, "out"),
            "build_user_prompt({r})"
        );
    }
    for c in arr(&p["details_prompt"]) {
        assert_eq!(
            build_details_prompt(&obj(&c["card"])),
            st(c, "out"),
            "build_details_prompt({})",
            c["card"]
        );
    }
}

#[test]
fn golden_schemas() {
    let s = load("schemas.json");
    assert_eq!(json_dumps(&card_json_schema(), true), st(&s, "card"));
    assert_eq!(json_dumps(&details_json_schema(), true), st(&s, "details"));
}

#[test]
fn golden_validate() {
    for c in arr(&load("validate.json")) {
        let errors: Vec<String> = strs(c, "errors");
        assert_eq!(
            validate_card(&obj(&c["card"])),
            errors,
            "validate_card({})",
            c["card"]
        );
    }
}

#[test]
fn golden_note() {
    for c in arr(&load("note.json")) {
        let grammar = Some(&c["grammar"]).filter(|g| !g.is_null());
        let details = Some(&c["details"]).filter(|d| !d.is_null());
        let out = build_note(
            st(c, "expression"),
            c["is_base_form"].as_bool().unwrap_or(false),
            grammar,
            st(c, "source"),
            c["book_title"].as_str(),
            c["author"].as_str(),
            details,
        );
        assert_eq!(out, st(c, "note"), "build_note({c})");
    }
}

#[test]
fn golden_apkg_ids() {
    let a = load("apkg.json");
    for g in arr(&a["guids"]) {
        assert_eq!(
            guid_for(&[st(g, "text"), st(g, "expression")]),
            st(g, "guid"),
            "guid_for({g})"
        );
    }
    for d in arr(&a["deck_ids"]) {
        assert_eq!(
            deck_id(st(d, "name")),
            d["id"].as_i64().expect("id"),
            "deck_id({d})"
        );
    }
    let s = anki_cloze::config::Settings::default();
    assert_eq!(s.apkg.model_id, a["model_id"].as_i64().expect("model_id"));
}
