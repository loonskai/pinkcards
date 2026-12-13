//! Dedup key normalisation and slugs (`dedup.py`).

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

use crate::py;

/// NFC + lowercase + collapsed/trimmed whitespace.
pub fn normalize(s: &str) -> String {
    let nfc: String = s.nfc().collect();
    py::lower(py::strip(&py::collapse_ws(&nfc)))
}

pub fn dedup_key(language: &str, expression: &str) -> (String, String) {
    (language.to_string(), normalize(expression))
}

pub fn slugify(s: &str) -> String {
    let stripped: String = s
        .nfkd()
        .filter(|c| canonical_combining_class(*c) == 0)
        .collect();
    let lowered = py::lower(&stripped);
    let mut out = String::with_capacity(lowered.len());
    let mut in_sep = false;
    for c in lowered.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            in_sep = false;
        } else if !in_sep {
            out.push('-');
            in_sep = true;
        }
    }
    out.trim_matches('-').to_string()
}
