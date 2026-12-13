//! Port of `backend/tests/test_validate_note.py`.
use anki_cloze::generator::note::{build_note, reference_line, source_line};
use anki_cloze::generator::validate::validate_card;
use serde_json::{Map, Value, json};

fn ok() -> Map<String, Value> {
    match json!({
        "text": "Wczoraj w końcu {{c1::osiągnąłem cel}}.", "translation": "Вчера я наконец <b>достиг цели</b>.",
        "expression": "osiągnąć cel", "form_used": "osiągnąłem cel", "is_base_form": false, "language": "pl",
    }) {
        Value::Object(m) => m,
        _ => unreachable!(),
    }
}

fn with(patch: Value) -> Map<String, Value> {
    let mut c = ok();
    if let Value::Object(p) = patch {
        c.extend(p);
    }
    c
}

#[test]
fn test_valid() {
    assert!(validate_card(&ok()).is_empty());
}

#[test]
fn test_invalid() {
    let cases = [
        (json!({"text": "Brak cloze."}), "no {{c1"),
        (json!({"text": "To {{c1::jest"}), "no {{c1"),
        (
            json!({"text": "To {{c2::jest}}.", "form_used": "jest"}),
            "only c1",
        ),
        (
            json!({"text": "A {{c1::x}} {{c2::y}}", "form_used": "x"}),
            "only c1",
        ),
        (
            json!({"text": "A {{c1::x}} }}", "form_used": "x"}),
            "unbalanced",
        ),
        (json!({"translation": "Нет жирного"}), "<b>"),
        (json!({"form_used": "osiągnął cel"}), "form_used"),
        (json!({"expression": " "}), "expression"),
        (json!({"language": "polish"}), "language"),
        (json!({"is_base_form": true}), "is_base_form"),
    ];
    for (patch, frag) in cases {
        let errs = validate_card(&with(patch.clone()));
        assert!(errs.iter().any(|e| e.contains(frag)), "{patch}: {errs:?}");
    }
}

#[test]
fn test_split_expression() {
    let mut c = with(
        json!({"text": "Je {{c1::ne}} le vois {{c1::jamais}}.", "form_used": "ne … jamais",
                            "expression": "ne … jamais", "is_base_form": true, "language": "fr"}),
    );
    assert!(validate_card(&c).is_empty());
    c.insert("form_used".into(), json!("ne jamais"));
    assert!(validate_card(&c).is_empty());
}

#[test]
fn test_base_form_ok() {
    let c = with(
        json!({"form_used": "Osiągnąć  cel", "text": "Chcę {{c1::osiągnąć cel}}.", "is_base_form": true}),
    );
    assert!(validate_card(&c).is_empty());
}

#[test]
fn test_note_variants() {
    let r = |e: &str, b: bool, g: Value| reference_line(e, b, Some(&g));
    assert_eq!(r("dom", true, json!({})), "");
    assert_eq!(
        r("osiągnąć cel", false, json!({})),
        "Base form: osiągnąć cel"
    );
    assert_eq!(
        r("dom", false, json!({"gender": "m"})),
        "Base form: dom (m.)"
    );
    assert_eq!(
        r("dom", true, json!({"gender": "m"})),
        "Base form: dom (m.)"
    );
    assert_eq!(
        r("pain", false, json!({"gender": "m", "article": "le"})),
        "Base form: le pain"
    );
    assert_eq!(
        r("maison", false, json!({"gender": "f", "article": "la"})),
        "Base form: la maison"
    );
    assert_eq!(
        r("arbre", false, json!({"gender": "m", "article": "l'"})),
        "Base form: l'arbre (m.)"
    );
    assert_eq!(
        r("skakać", false, json!({"aspect_pair": "skakać / skoczyć"})),
        "Base form: skakać / skoczyć"
    );
    assert_eq!(
        r(
            "osiągnąć cel",
            false,
            json!({"aspect_pair": "osiągać / osiągnąć"})
        ),
        "Base form: osiągać / osiągnąć cel"
    );
}

#[test]
fn test_source_lines() {
    assert_eq!(
        source_line("readwise", Some("Title"), Some("Author")),
        "Title — Author · Kindle"
    );
    assert_eq!(
        source_line("zotero", Some("Title"), Some("Author")),
        "Title — Author · Zotero"
    );
    assert_eq!(source_line("zotero", Some("Title"), None), "Title · Zotero");
    assert_eq!(source_line("gsheets", None, None), "Notes");
}

#[test]
fn test_build_note_owner_example() {
    let g = json!({"aspect_pair": "osiągać / osiągnąć"});
    let n = build_note("osiągnąć cel", false, Some(&g), "gsheets", None, None, None);
    assert_eq!(
        n,
        "Base form: osiągać / osiągnąć cel<br><div class=\"pc-source\">Notes</div>"
    );
    assert_eq!(
        build_note(
            "dom",
            true,
            Some(&json!({})),
            "readwise",
            Some("T"),
            Some("A"),
            None
        ),
        "<div class=\"pc-source\">T — A · Kindle</div>"
    );
}
