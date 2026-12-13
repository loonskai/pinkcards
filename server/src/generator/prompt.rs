//! Default system prompts and user prompt builders (`generator/prompt.py`).

use std::sync::LazyLock;

use sha2::{Digest, Sha256};

use super::GenerationRequest;
use crate::tts::base::{hex, tts_text};
use serde_json::Value;

pub const DETAILS_RULES: &str = r#"  * contractions: EVERY merged or elided form in the sentence, as {form, parts}: au/aux = à + le/les, du/des = de + le/les, j'y, qu'il, l'on, -t-il, and so on ("parts" like "que + il"). Empty list if there are none.
  * words: base forms of the NON-TRIVIAL words, as {form, base, note_ru}: at most ~5, only words a B1 learner may not know, or with a notable form, gender or government. Skip basic function words, articles, pronouns, possessives, common adverbs/time words (trop, tard, mon, demain...) and common forms of être/avoir. EXCLUDE every word that is part of the clozed item or the expression (it already has the base-form line). note_ru is shown in parentheses after the word, so it must be SHORT (a few Russian words) or empty, with no parentheses of its own. For nouns note_ru is just the gender, "m." or "f." (shown as "problème (m.)"), unless a gloss is really needed; then "m., gloss". If the form is already the base form, repeat it in both `form` and `base`.
  * construction: ONE note on the main grammatical construction around the clozed item (mood or tense choice, agreement, a fixed government like "se rendre compte de"), as {explanation_ru}: 1-2 sentences in Russian, keeping French grammar terms in French. null if nothing is notable.
  * etymology: of the clozed item's base form ONLY. A short chain with glosses in Russian, as {text_ru, confidence}. If you are not confident, return null. NEVER invent intermediate forms. Report the confidence honestly (high/medium/low)."#;

pub const DEFAULT_CARD_PROMPT: &str = r#"You create ONE Anki cloze flashcard for a Russian-speaking learner of Polish, French or English.

Rules:
- LANGUAGE: detect it from the expression plus the source metadata, unless a fixed language is given (then do NOT detect; use it, confidence "high"). A word can exist in several languages (e.g. "pain"): use the book's language as evidence and lower the confidence when ambiguous. Use ISO 639-1 codes.
- MEANING: choose the most likely meaning given the source and any instruction. Produce exactly one card.
- FORM: PREFER A NON-BASE FORM (another case, number, person, tense, mood) whenever it reads naturally. Use the base form only if it is the natural choice. Never use a form from the excluded-forms list.
- SENTENCE: short, natural, everyday, in the target language, with enough context to pin down the meaning AND make the required form inferable from the Russian translation (the learner types the answer, so it must be fair).
- CLOZE: only {{c1::...}}. Wrap the exact form as it appears in the sentence. For split expressions (ne ... jamais, put it off, Polish "się") every part gets c1 separately. `form_used` is the cloze content (parts joined by a space).
- EXPRESSION: the dictionary/base form (infinitive, nominative singular, fixed phrase), keeping any fixed object (e.g. "osiągnąć cel").
- TRANSLATION: natural Russian (not word-for-word), with the equivalent of the clozed item wrapped in <b>...</b>.
- GRAMMAR: gender (m/f/n) and, for French nouns, article (le/la/l'); for Polish verbs, aspect_pair as "imperfective / perfective" (e.g. "skakać / skoczyć"); otherwise null.
- HINT: empty unless another common target-language synonym would also fit the Russian prompt; then "не <synonym>".
- meaning_gloss_ru: short Russian gloss of the chosen meaning.
- DETAILS: learning notes about the sentence, written to the `details` object. Produce it ONLY if the card's language is in the "details enabled for" list given in the user message; otherwise `details` is null. All explanations are in Russian; target-language terms, forms and examples stay in the target language.
{details_rules}
Return JSON matching the schema only."#;

pub const DEFAULT_DETAILS_PROMPT: &str = r#"You write learning notes (the `details` object) for ONE existing Anki cloze sentence, for a Russian-speaking learner. Do NOT change or rewrite the sentence; only annotate it.

Rules:
- All explanations are in Russian; target-language terms, forms and examples stay in the target language.
- The sentence is given with the cloze either filled in or marked; the clozed item is the "form used".
{details_rules}
Return JSON matching the schema only."#;

pub const DETAILS_RULES_PLACEHOLDER: &str = "{details_rules}";

/// Substitute `{details_rules}` in `template`; if omitted by the user, append the rules block.
pub fn render_prompt(template: &str, details_rules: &str) -> String {
    if template.contains(DETAILS_RULES_PLACEHOLDER) {
        template.replace(DETAILS_RULES_PLACEHOLDER, details_rules)
    } else {
        format!("{}\n{details_rules}", crate::py::rstrip_newlines(template))
    }
}

/// Short stable hash of the effective system prompts (stored in `cards.prompt_version`).
pub fn prompt_hash(card_system: &str, details_system: &str) -> String {
    let mut h = Sha256::new();
    h.update(card_system.as_bytes());
    h.update(b"\x00");
    h.update(details_system.as_bytes());
    hex(&h.finalize())[..8].to_string()
}

pub static SYSTEM_V1: LazyLock<String> =
    LazyLock::new(|| render_prompt(DEFAULT_CARD_PROMPT, DETAILS_RULES));

pub static DETAILS_SYSTEM: LazyLock<String> =
    LazyLock::new(|| render_prompt(DEFAULT_DETAILS_PROMPT, DETAILS_RULES));

pub fn details_enabled_line(langs: &[String]) -> String {
    let l = langs.join(", ");
    format!(
        "Details enabled for: [{l}]. Produce `details` only if the card's language is one of [{l}]; otherwise null."
    )
}

/// Python `f"{x}"` for a value taken from a card dict (`None` for missing/null).
fn fmt(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "None".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => if *b { "True" } else { "False" }.into(),
        Some(other) => other.to_string(),
    }
}

pub fn build_details_prompt(c: &serde_json::Map<String, Value>) -> String {
    let text = c.get("text").and_then(Value::as_str);
    [
        format!("Language: {}", fmt(c.get("language"))),
        format!("Sentence (cloze filled in): {}", tts_text(text)),
        format!("Sentence (cloze marked): {}", fmt(c.get("text"))),
        format!("Clozed form used: {}", fmt(c.get("form_used"))),
        format!(
            "Expression (base form of the clozed item): {}",
            fmt(c.get("expression"))
        ),
        format!("Russian translation: {}", fmt(c.get("translation"))),
    ]
    .join("\n")
}

fn some(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|x| !x.is_empty())
}

pub fn build_user_prompt(r: &GenerationRequest) -> String {
    let mut l = vec![
        format!("Expression/highlight: \"{}\"", r.text),
        format!("Source kind: {}", r.source),
    ];
    if let Some(x) = some(&r.book_title) {
        l.push(format!("Book/title: {x}"));
    }
    if let Some(x) = some(&r.author) {
        l.push(format!("Author: {x}"));
    }
    if let Some(x) = some(&r.zotero_language) {
        l.push(format!("Zotero language field (evidence): {x}"));
    }
    if let Some(fixed) = some(&r.force_language).or(some(&r.language_hint)) {
        l.push(format!(
            "FIXED language: {fixed}. Do not detect the language; set language_confidence=high."
        ));
    }
    if let Some(x) = some(&r.instruction) {
        l.push(format!("Instruction from the learner: {x}"));
    }
    if let Some(x) = some(&r.lemma) {
        l.push(format!("The lemma (use as \"expression\"): \"{x}\""));
    }
    if !r.excluded_meanings.is_empty() {
        l.push(format!(
            "Meanings ALREADY USED (choose a different meaning): {}",
            r.excluded_meanings.join("; ")
        ));
    }
    if !r.excluded_forms.is_empty() {
        l.push(format!(
            "Forms ALREADY USED (do not reuse): {}",
            r.excluded_forms.join("; ")
        ));
    }
    if let Some(x) = some(&r.regen_instruction) {
        l.push(format!("Reviewer's regeneration instruction: {x}"));
    }
    if let Some(langs) = &r.details_languages {
        l.push(details_enabled_line(langs));
    }
    l.join("\n")
}
