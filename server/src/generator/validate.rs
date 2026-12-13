//! Code-side validation of generated cards. Cards failing here are never shown as ready to approve.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use crate::dedup::normalize;
use crate::py;
use crate::tts::base::re;

static CLOZE_RE: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\{\{c(\d+)::(.*?)\}\}"));
static ELLIPSIS_RE: LazyLock<Regex> = LazyLock::new(|| re(r"…|\.\.\."));
static BOLD_RE: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<b>.+?</b>"));

pub fn cloze_parts(text: &str) -> Vec<(String, String)> {
    CLOZE_RE
        .captures_iter(text)
        .map(|c| {
            (
                c.get(1).map_or("", |m| m.as_str()).to_string(),
                c.get(2).map_or("", |m| m.as_str()).to_string(),
            )
        })
        .collect()
}

fn squash(s: &str) -> String {
    normalize(&ELLIPSIS_RE.replace_all(s, " "))
}

/// Cloze-only checks; reused by the Anki sink before each addNote.
pub fn validate_cloze_text(text: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let parts = cloze_parts(text);
    if parts.is_empty() {
        errs.push("text has no {{c1::…}} cloze".to_string());
        return errs;
    }
    if parts.iter().any(|(n, _)| n != "1") {
        errs.push("only c1 is allowed".into());
    }
    if parts.iter().any(|(_, c)| py::strip(c).is_empty()) {
        errs.push("empty cloze".into());
    }
    let leftover = CLOZE_RE.replace_all(text, "");
    if leftover.contains("{{") || leftover.contains("}}") {
        errs.push("unbalanced braces".into());
    }
    errs
}

/// `(c.get(key) or "")` for string fields of a card dict.
pub fn s<'a>(c: &'a Map<String, Value>, key: &str) -> &'a str {
    c.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Python `^[a-z]{2}$` (with `re.match`, `$` also matches before a final newline).
fn valid_lang(l: &str) -> bool {
    let l = l.strip_suffix('\n').unwrap_or(l);
    l.len() == 2 && l.bytes().all(|b| b.is_ascii_lowercase())
}

/// `c` has keys text, translation, expression, form_used, is_base_form, language.
pub fn validate_card(c: &Map<String, Value>) -> Vec<String> {
    let text = s(c, "text");
    let mut errs = validate_cloze_text(text);
    let parts = cloze_parts(text);
    if !parts.is_empty() && errs.is_empty() {
        let joined = parts
            .iter()
            .map(|(_, p)| p.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if squash(&joined) != squash(s(c, "form_used")) {
            errs.push(format!(
                "cloze content {} != form_used {}",
                py::repr(&joined),
                py::repr_opt(c.get("form_used").and_then(Value::as_str))
            ));
        }
    }
    if !BOLD_RE.is_match(s(c, "translation")) {
        errs.push("translation has no <b>…</b>".into());
    }
    if py::strip(s(c, "expression")).is_empty() {
        errs.push("expression is empty".into());
    }
    if !valid_lang(s(c, "language")) {
        errs.push(format!(
            "invalid language code {}",
            py::repr_opt(c.get("language").and_then(Value::as_str))
        ));
    }
    if c.get("is_base_form").is_some_and(py::truthy)
        && squash(s(c, "form_used")) != squash(s(c, "expression"))
    {
        errs.push("is_base_form is true but form_used != expression".into());
    }
    errs
}
