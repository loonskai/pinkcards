//! User settings (ADR 0001): effective value = DB value, else the `config.toml` / built-in default.
//!
//! `UserSettings` is a set of overrides plus the base `Settings`; its accessors are synchronous. Live reads go
//! through `Store`: call `user_settings(store, base)` at the point of use (values are read at call time), and a
//! job keeps the `UserSettings` it took when it started (the snapshot).

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::config::Settings;
use crate::generator::prompt::{
    DEFAULT_CARD_PROMPT, DEFAULT_DETAILS_PROMPT, DETAILS_RULES, prompt_hash, render_prompt,
};
use crate::py;
use crate::store::{self, Store};

pub const LANGUAGES: [&str; 3] = ["en", "pl", "fr"];

const LANG_FIELDS: [(&str, Kind); 5] = [
    ("deck", Kind::StrOrNull),
    ("details", Kind::Bool),
    ("audio", Kind::Bool),
    ("voice", Kind::Str),
    ("voice_instruction", Kind::Str),
];

const GLOBAL_FIELDS: [(&str, Kind); 5] = [
    ("generator.model", Kind::NonEmptyStr),
    ("tts.model", Kind::Str),
    ("prompts.card", Kind::NonEmptyStr),
    ("prompts.details_rules", Kind::NonEmptyStr),
    ("prompts.details", Kind::NonEmptyStr),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    StrOrNull,
    Bool,
    Str,
    NonEmptyStr,
}

/// A rejected setting key or value (`ValueError` in Python); the message is shown to the user.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct SettingError(pub String);

pub fn all_keys() -> Vec<String> {
    let mut keys = Vec::new();
    for lang in LANGUAGES {
        for (field, _) in LANG_FIELDS {
            keys.push(format!("languages.{lang}.{field}"));
        }
    }
    keys.extend(GLOBAL_FIELDS.iter().map(|(k, _)| k.to_string()));
    keys
}

pub fn key_kind(key: &str) -> Result<Kind, SettingError> {
    if let Some((_, k)) = GLOBAL_FIELDS.iter().find(|(g, _)| *g == key) {
        return Ok(*k);
    }
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() == 3 && parts[0] == "languages" && LANGUAGES.contains(&parts[1]) {
        if let Some((_, k)) = LANG_FIELDS.iter().find(|(f, _)| *f == parts[2]) {
            return Ok(*k);
        }
    }
    Err(SettingError(format!(
        "unknown setting key: {}",
        py::repr(key)
    )))
}

pub fn validate_setting(key: &str, value: &Value) -> Result<Value, SettingError> {
    match key_kind(key)? {
        Kind::Bool => match value {
            Value::Bool(_) => Ok(value.clone()),
            _ => Err(SettingError(format!("{key} must be a boolean"))),
        },
        Kind::StrOrNull => match value {
            Value::Null => Ok(Value::Null),
            Value::String(s) => {
                let v = py::strip(s);
                Ok(if v.is_empty() {
                    Value::Null
                } else {
                    Value::from(v)
                })
            }
            _ => Err(SettingError(format!("{key} must be a string or null"))),
        },
        Kind::Str => match value {
            Value::String(s) => Ok(Value::from(py::strip(s))),
            _ => Err(SettingError(format!("{key} must be a string"))),
        },
        Kind::NonEmptyStr => match value {
            Value::String(s) if !py::strip(s).is_empty() => Ok(if key.starts_with("prompts.") {
                value.clone()
            } else {
                Value::from(py::strip(s))
            }),
            _ => Err(SettingError(format!("{key} must be a non-empty string"))),
        },
    }
}

#[derive(Debug, Clone)]
pub struct UserSettings {
    pub base: Arc<Settings>,
    overrides: Map<String, Value>,
}

/// Current effective settings (reads the `settings` table now).
pub async fn user_settings(store: &Store, base: &Arc<Settings>) -> store::Result<UserSettings> {
    Ok(UserSettings::new(base.clone(), store.get_settings().await?))
}

fn truthy_str(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}

impl UserSettings {
    pub fn new(base: Arc<Settings>, overrides: Map<String, Value>) -> Self {
        Self { base, overrides }
    }

    /// Defaults only (no overrides).
    pub fn defaults(base: Arc<Settings>) -> Self {
        Self::new(base, Map::new())
    }

    pub fn overrides(&self) -> &Map<String, Value> {
        &self.overrides
    }

    pub fn default_value(&self, key: &str) -> Result<Value, SettingError> {
        key_kind(key)?;
        let b = &self.base;
        Ok(match key {
            "generator.model" => Value::from(b.generator.model.clone()),
            "tts.model" => Value::from(b.tts.model.clone()),
            "prompts.card" => Value::from(DEFAULT_CARD_PROMPT),
            "prompts.details_rules" => Value::from(DETAILS_RULES),
            "prompts.details" => Value::from(DEFAULT_DETAILS_PROMPT),
            _ => {
                let parts: Vec<&str> = key.split('.').collect();
                let (lang, field) = (parts[1], parts[2]);
                match field {
                    "deck" => b
                        .anki
                        .decks
                        .get(lang)
                        .filter(|d| !d.is_empty())
                        .map_or(Value::Null, |d| Value::from(d.clone())),
                    "details" => {
                        Value::from(b.details.languages.get(lang).is_some_and(|c| c.enabled))
                    }
                    "audio" => Value::from(b.tts.languages.get(lang).is_some_and(|c| c.enabled)),
                    "voice" => Value::from(
                        b.tts
                            .languages
                            .get(lang)
                            .map(|c| c.voice.clone())
                            .unwrap_or_default(),
                    ),
                    "voice_instruction" => Value::from(""),
                    _ => {
                        return Err(SettingError(format!(
                            "unknown setting key: {}",
                            py::repr(key)
                        )));
                    }
                }
            }
        })
    }

    pub fn get(&self, key: &str) -> Result<Value, SettingError> {
        key_kind(key)?;
        match self.overrides.get(key) {
            Some(v) => Ok(v.clone()),
            None => self.default_value(key),
        }
    }

    /// Value of a key known to be valid (typed accessors).
    fn known(&self, key: &str) -> Value {
        self.get(key).unwrap_or(Value::Null)
    }

    /// Full payload for GET /api/settings: effective values, defaults, overridden keys, languages.
    pub fn dump(&self) -> Value {
        let mut values = Map::new();
        let mut defaults = Map::new();
        let mut overridden = Vec::new();
        for k in all_keys() {
            let d = self.default_value(&k).unwrap_or(Value::Null);
            defaults.insert(k.clone(), d.clone());
            if let Some(v) = self.overrides.get(&k) {
                values.insert(k.clone(), v.clone());
                overridden.push(k);
            } else {
                values.insert(k, d);
            }
        }
        json!({"languages": LANGUAGES, "values": values, "defaults": defaults, "overridden": overridden})
    }

    // ---- typed accessors ----
    pub fn deck(&self, lang: Option<&str>) -> Option<String> {
        let lang = lang.filter(|l| !l.is_empty())?;
        if LANGUAGES.contains(&lang) {
            return self
                .known(&format!("languages.{lang}.deck"))
                .as_str()
                .map(str::to_string);
        }
        self.base
            .anki
            .decks
            .get(lang)
            .filter(|d| !d.is_empty())
            .cloned()
    }

    /// language -> deck, sorted by language, only languages with a deck.
    pub fn decks(&self) -> Vec<(String, String)> {
        let mut langs: BTreeSet<String> = LANGUAGES.iter().map(|s| s.to_string()).collect();
        langs.extend(self.base.anki.decks.keys().cloned());
        langs
            .into_iter()
            .filter_map(|l| {
                let d = self.deck(Some(&l)).filter(|d| !d.is_empty())?;
                Some((l, d))
            })
            .collect()
    }

    pub fn supported_languages(&self) -> BTreeSet<String> {
        self.decks().into_iter().map(|(l, _)| l).collect()
    }

    pub fn details_enabled(&self, lang: Option<&str>) -> bool {
        let Some(lang) = lang.filter(|l| !l.is_empty()) else {
            return false;
        };
        if LANGUAGES.contains(&lang) {
            return py::truthy(&self.known(&format!("languages.{lang}.details")));
        }
        self.base.details_enabled(Some(lang))
    }

    pub fn details_languages(&self) -> Vec<String> {
        let mut langs: BTreeSet<String> = LANGUAGES.iter().map(|s| s.to_string()).collect();
        langs.extend(self.base.details.languages.keys().cloned());
        langs
            .into_iter()
            .filter(|l| self.details_enabled(Some(l)))
            .collect()
    }

    pub fn tts_model(&self) -> String {
        self.known("tts.model").as_str().unwrap_or("").to_string()
    }

    pub fn tts_audio_on(&self, lang: Option<&str>) -> bool {
        let Some(lang) = lang.filter(|l| !l.is_empty()) else {
            return false;
        };
        if LANGUAGES.contains(&lang) {
            return py::truthy(&self.known(&format!("languages.{lang}.audio")));
        }
        self.base.tts.languages.get(lang).is_some_and(|c| c.enabled)
    }

    pub fn tts_voice(&self, lang: Option<&str>) -> String {
        let Some(lang) = lang.filter(|l| !l.is_empty()) else {
            return String::new();
        };
        if LANGUAGES.contains(&lang) {
            return truthy_str(&self.known(&format!("languages.{lang}.voice")))
                .unwrap_or("")
                .to_string();
        }
        self.base
            .tts
            .languages
            .get(lang)
            .map(|c| c.voice.clone())
            .unwrap_or_default()
    }

    pub fn tts_voice_instruction(&self, lang: Option<&str>) -> String {
        match lang {
            Some(l) if LANGUAGES.contains(&l) => {
                truthy_str(&self.known(&format!("languages.{l}.voice_instruction")))
                    .unwrap_or("")
                    .to_string()
            }
            _ => String::new(),
        }
    }

    /// Audio is generated only if the language is enabled AND a model and a voice are configured.
    pub fn tts_enabled(&self, lang: Option<&str>) -> bool {
        self.tts_audio_on(lang) && !self.tts_model().is_empty() && !self.tts_voice(lang).is_empty()
    }

    pub fn generator_model(&self) -> String {
        self.known("generator.model")
            .as_str()
            .unwrap_or("")
            .to_string()
    }

    fn known_str(&self, key: &str) -> String {
        self.known(key).as_str().unwrap_or("").to_string()
    }

    pub fn card_system_prompt(&self) -> String {
        render_prompt(
            &self.known_str("prompts.card"),
            &self.known_str("prompts.details_rules"),
        )
    }

    pub fn details_system_prompt(&self) -> String {
        render_prompt(
            &self.known_str("prompts.details"),
            &self.known_str("prompts.details_rules"),
        )
    }

    pub fn prompt_version(&self) -> String {
        prompt_hash(&self.card_system_prompt(), &self.details_system_prompt())
    }
}
