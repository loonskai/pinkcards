//! Builds the NOTE field in code (never by the LLM). All wording lives here.

use serde_json::{Map, Value};

use crate::models::source_kind;
use crate::py;

pub const BASE_FORM_LABEL: &str = "Base form: ";
pub const CONTRACTIONS_LABEL: &str = "Слияния:";
pub const WORDS_LABEL: &str = "Формы:";
pub const CONSTRUCTION_LABEL: &str = "Грамматика:";
pub const ETYMOLOGY_LABEL: &str = "Этимология:";
pub const SEP: &str = " · ";

fn get_str<'a>(m: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a str> {
    m.and_then(|m| m.get(key)).and_then(Value::as_str)
}

pub fn reference_line(expression: &str, is_base_form: bool, grammar: Option<&Value>) -> String {
    let g = grammar.and_then(Value::as_object);
    let gender = get_str(g, "gender").filter(|x| !x.is_empty());
    let article = get_str(g, "article").filter(|x| !x.is_empty());
    let aspect = py::strip(get_str(g, "aspect_pair").unwrap_or(""));
    let shown = if !aspect.is_empty() {
        // "osiągnąć cel" + "osiągać / osiągnąć" -> "osiągać / osiągnąć cel"
        let words = py::split_ws(expression);
        let tail = if words.len() > 1 && aspect.contains(words[0]) {
            words[1..].join(" ")
        } else {
            String::new()
        };
        py::strip(&format!("{aspect} {tail}")).to_string()
    } else if matches!(article, Some("le") | Some("la")) {
        format!("{} {expression}", article.unwrap_or(""))
    } else if article == Some("l'") {
        format!(
            "l'{expression}{}",
            gender.map(|g| format!(" ({g}.)")).unwrap_or_default()
        )
    } else if let Some(g) = gender {
        format!("{expression} ({g}.)")
    } else {
        expression.to_string()
    };
    if is_base_form && gender.is_none() && article.is_none() && aspect.is_empty() {
        return String::new();
    }
    format!("{BASE_FORM_LABEL}{shown}")
}

pub fn source_line(source: &str, book_title: Option<&str>, author: Option<&str>) -> String {
    let kind = source_kind(source);
    if kind == "sheets" {
        return "Notes".into();
    }
    let label = if kind == "kindle" { "Kindle" } else { "Zotero" };
    let who = [book_title, author]
        .into_iter()
        .flatten()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" — ");
    if who.is_empty() {
        label.to_string()
    } else {
        format!("{who} · {label}")
    }
}

fn e(x: &str) -> String {
    py::html_escape(py::strip(x))
}

fn label(text: &str) -> String {
    format!("<span class=\"pc-label\">{text}</span>")
}

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn list<'a>(d: Option<&'a Map<String, Value>>, key: &str) -> &'a [Value] {
    d.and_then(|d| d.get(key))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Contractions / forms / grammar / etymology lines (HTML, LLM text escaped). Empty sections are omitted.
pub fn details_lines(details: Option<&Value>) -> Vec<String> {
    let d = details.and_then(Value::as_object);
    let mut lines = Vec::new();
    let contr: Vec<String> = list(d, "contractions")
        .iter()
        .filter(|c| {
            !py::strip(field(c, "form")).is_empty() && !py::strip(field(c, "parts")).is_empty()
        })
        .map(|c| format!("{} = {}", e(field(c, "form")), e(field(c, "parts"))))
        .collect();
    if !contr.is_empty() {
        lines.push(format!("{} {}", label(CONTRACTIONS_LABEL), contr.join(SEP)));
    }
    let mut words = Vec::new();
    for w in list(d, "words") {
        let form = py::strip(field(w, "form"));
        let base = py::strip(field(w, "base"));
        let note = py::strip(field(w, "note_ru"));
        if form.is_empty() && base.is_empty() {
            continue;
        }
        let shown =
            if base.is_empty() || form.is_empty() || py::casefold(form) == py::casefold(base) {
                e(if base.is_empty() { form } else { base })
            } else {
                format!("{} → {}", e(form), e(base))
            };
        let suffix = if note.is_empty() {
            String::new()
        } else {
            format!(" ({})", e(note))
        };
        words.push(shown + &suffix);
    }
    if !words.is_empty() {
        lines.push(format!("{} {}", label(WORDS_LABEL), words.join(SEP)));
    }
    let cons = d
        .and_then(|d| d.get("construction"))
        .map_or("", |c| field(c, "explanation_ru"));
    let cons = py::strip(cons);
    if !cons.is_empty() {
        lines.push(format!("{} {}", label(CONSTRUCTION_LABEL), e(cons)));
    }
    let ety = d.and_then(|d| d.get("etymology"));
    let text = py::strip(ety.map_or("", |x| field(x, "text_ru")));
    let conf = ety
        .and_then(|x| x.get("confidence"))
        .and_then(Value::as_str);
    if !text.is_empty() && matches!(conf, Some("high") | Some("medium")) {
        // low confidence = not shown at all
        let q = if conf == Some("medium") { " (?)" } else { "" };
        lines.push(format!("{} {}{q}", label(ETYMOLOGY_LABEL), e(text)));
    }
    lines
}

/// base-form line, then the details block, then the source line (last).
pub fn build_note(
    expression: &str,
    is_base_form: bool,
    grammar: Option<&Value>,
    source: &str,
    book_title: Option<&str>,
    author: Option<&str>,
    details: Option<&Value>,
) -> String {
    let mut out = reference_line(expression, is_base_form, grammar);
    let dl = details_lines(details);
    if !dl.is_empty() {
        out += &format!("<div class=\"pc-details\">{}</div>", dl.join("<br>"));
    }
    let src = source_line(source, book_title, author);
    if !src.is_empty() {
        if !out.is_empty() && dl.is_empty() {
            out += "<br>";
        }
        out += &format!("<div class=\"pc-source\">{src}</div>");
    }
    out
}
