//! Spoken text, audio hashes and file names (`tts/base.py`).

use std::sync::LazyLock;

use regex::Regex;
use sha1::{Digest, Sha1};

use crate::py;

/// Python's `\s` (str patterns) as a regex class body.
pub const PY_WS: &str = r"\t\n\x0B\x0C\r\x1C-\x1F \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}";

static CLOZE_RE: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\{\{c\d+::(.*?)\}\}"));
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]*>"));
static BR_RE: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"(?i)<[{PY_WS}]*(br|/p|/div|/li)[{PY_WS}]*/?>")));

/// Compile a constant pattern. The patterns are literals covered by tests, so failure is a programming error;
/// an unmatchable regex is used instead of panicking.
pub fn re(p: &str) -> Regex {
    Regex::new(p).unwrap_or_else(|_| {
        tracing::error!("invalid built-in regex {p}");
        Regex::new(r"[^\s\S]").unwrap_or_else(|_| unreachable!())
    })
}

/// Sample sentences per language (TTS settings preview).
pub fn sample(language: &str) -> Option<&'static str> {
    match language {
        "fr" => Some("Il ne mange jamais de pain, mais elle a mangé une pomme hier soir."),
        "pl" => Some("Wczoraj wieczorem skoczył do wody, bo było bardzo gorąco."),
        "en" => Some("She hadn't expected him to arrive so early on a Sunday morning."),
        _ => None,
    }
}

/// Cloze markup -> the plain sentence with every cloze filled in, as it should be spoken.
pub fn tts_text(card_text: Option<&str>) -> String {
    let t = card_text.unwrap_or("");
    let t = CLOZE_RE.replace_all(t, |c: &regex::Captures| {
        let inner = c.get(1).map_or("", |m| m.as_str());
        inner.split("::").next().unwrap_or("").to_string()
    });
    let t = BR_RE.replace_all(&t, " ");
    let t = TAG_RE.replace_all(&t, "");
    let t = py::html_unescape(&t);
    py::strip(&py::collapse_ws(&t)).to_string()
}

fn sha1_hex(data: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(data);
    hex(&h.finalize())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha1_of(s: &str) -> String {
    sha1_hex(s.as_bytes())
}

pub fn text_hash(card_text: Option<&str>, instruction: &str) -> String {
    let spoken = tts_text(card_text);
    let instr = py::strip(instruction);
    if instr.is_empty() {
        sha1_of(&spoken)
    } else {
        sha1_of(&format!("{spoken}\n{instr}"))
    }
}

/// Unique in Anki's shared media folder, and a different sentence never reuses it.
pub fn audio_filename(card_id: i64, text_hash: &str) -> String {
    let short: String = text_hash.chars().take(8).collect();
    format!("pinkcards_{card_id}_{short}.mp3")
}
