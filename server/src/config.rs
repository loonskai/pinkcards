//! Loads `config.toml` (infrastructure settings and User setting defaults) and `.env` (secrets).
//!
//! Read once at startup. Unknown sections and keys (for example the old `[reverso]` section) are ignored.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

/// Default OpenAI-compatible endpoint. Overridable with `generator.base_url` / `tts.base_url`.
pub const OPENROUTER_BASE_URL: &str = "https://openrouter.ai/api/v1";

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct StoreCfg {
    pub db_path: String,
    pub backup_dir: String,
    pub backup_keep: usize,
}

impl Default for StoreCfg {
    fn default() -> Self {
        Self {
            db_path: "./data/anki-cloze.db".into(),
            backup_dir: "./backups".into(),
            backup_keep: 20,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SyncCfg {
    pub max_cards_per_sync: i64,
}

impl Default for SyncCfg {
    fn default() -> Self {
        Self {
            max_cards_per_sync: 50,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ReadwiseCfg {
    pub pink_filter: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ZoteroCfg {
    pub base_url: String,
    pub annotation_type: String,
    pub color: String,
}

impl Default for ZoteroCfg {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:23119/api/users/0".into(),
            annotation_type: "underline".into(),
            color: String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct GsheetsCfg {
    pub service_account_file: String,
    pub range: String,
    pub sheet_name: String,
    /// language -> spreadsheet id (iteration order = sorted by language, like TOML tables in Python 3.7+
    /// keep file order; see `sheets_in_order`).
    pub sheets: toml::Table,
}

impl Default for GsheetsCfg {
    fn default() -> Self {
        Self {
            service_account_file: "./secrets/google_service_account.json".into(),
            range: "A:B".into(),
            sheet_name: String::new(),
            sheets: toml::Table::new(),
        }
    }
}

impl GsheetsCfg {
    /// `(language, spreadsheet id)` pairs in config-file order.
    pub fn sheets_in_order(&self) -> Vec<(String, String)> {
        self.sheets
            .iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct GeneratorCfg {
    pub provider: String,
    pub model: String,
    pub prompt_version: String,
    pub base_url: String,
}

impl Default for GeneratorCfg {
    fn default() -> Self {
        Self {
            provider: "openrouter".into(),
            model: String::new(),
            prompt_version: "v2".into(),
            base_url: OPENROUTER_BASE_URL.into(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AnkiCfg {
    pub connect_url: String,
    pub note_type: String,
    pub expected_fields: Vec<String>,
    pub decks: BTreeMap<String, String>,
}

impl Default for AnkiCfg {
    fn default() -> Self {
        Self {
            connect_url: "http://localhost:8765".into(),
            note_type: "Cloze".into(),
            expected_fields: ["Text", "Expression", "Translation", "HINT", "NOTE", "Audio"]
                .map(String::from)
                .to_vec(),
            decks: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ApkgCfg {
    pub model_id: i64,
    pub export_dir: String,
}

impl Default for ApkgCfg {
    fn default() -> Self {
        Self {
            model_id: 1660407719467,
            export_dir: "./exports".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct TtsLangCfg {
    pub enabled: bool,
    pub voice: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct TtsCfg {
    pub model: String,
    pub format: String,
    pub audio_dir: String,
    pub base_url: String,
    pub languages: BTreeMap<String, TtsLangCfg>,
}

impl Default for TtsCfg {
    fn default() -> Self {
        Self {
            model: String::new(),
            format: "mp3".into(),
            audio_dir: "./data/audio".into(),
            base_url: OPENROUTER_BASE_URL.into(),
            languages: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DetailsLangCfg {
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DetailsCfg {
    pub languages: BTreeMap<String, DetailsLangCfg>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LangCfg {
    pub native: String,
}

impl Default for LangCfg {
    fn default() -> Self {
        Self {
            native: "ru".into(),
        }
    }
}

/// Everything from `config.toml` plus the two secrets from `.env`.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(skip)]
    pub root: PathBuf,
    pub store: StoreCfg,
    pub sync: SyncCfg,
    pub readwise: ReadwiseCfg,
    pub zotero: ZoteroCfg,
    pub gsheets: GsheetsCfg,
    pub generator: GeneratorCfg,
    pub anki: AnkiCfg,
    pub apkg: ApkgCfg,
    pub tts: TtsCfg,
    pub details: DetailsCfg,
    pub lang: LangCfg,
    #[serde(skip)]
    pub openrouter_api_key: String,
    #[serde(skip)]
    pub readwise_token: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            root: repo_root(),
            store: StoreCfg::default(),
            sync: SyncCfg::default(),
            readwise: ReadwiseCfg::default(),
            zotero: ZoteroCfg::default(),
            gsheets: GsheetsCfg::default(),
            generator: GeneratorCfg::default(),
            anki: AnkiCfg::default(),
            apkg: ApkgCfg::default(),
            tts: TtsCfg::default(),
            details: DetailsCfg::default(),
            lang: LangCfg::default(),
            openrouter_api_key: String::new(),
            readwise_token: String::new(),
        }
    }
}

/// The repository root (parent of `server/`); `config.toml` lives there by default.
pub fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().map(Path::to_path_buf).unwrap_or(manifest)
}

fn expanduser(p: &str) -> PathBuf {
    if p == "~" || p.starts_with("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            let rest = p.trim_start_matches('~').trim_start_matches('/');
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(p)
}

/// Lexical normalisation plus symlink resolution of the longest existing prefix (like `Path.resolve()`).
fn resolve(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    if let Ok(c) = std::fs::canonicalize(&out) {
        return c;
    }
    // canonicalise the existing parent, keep the missing tail
    let mut tail = Vec::new();
    let mut cur = out.clone();
    while let Some(name) = cur.file_name().map(|n| n.to_os_string()) {
        cur.pop();
        tail.push(name);
        if let Ok(c) = std::fs::canonicalize(&cur) {
            let mut r = c;
            for t in tail.iter().rev() {
                r.push(t);
            }
            return r;
        }
    }
    out
}

impl Settings {
    pub fn path(&self, p: &str) -> PathBuf {
        let pp = expanduser(p);
        if pp.is_absolute() {
            pp
        } else {
            resolve(&self.root.join(pp))
        }
    }

    pub fn db_path(&self) -> PathBuf {
        if self.store.db_path == ":memory:" {
            return PathBuf::from(":memory:");
        }
        self.path(&self.store.db_path)
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.path(&self.store.backup_dir)
    }

    pub fn audio_dir(&self) -> PathBuf {
        self.path(&self.tts.audio_dir)
    }

    /// Audio is generated only if the language is enabled AND a model and a voice are configured.
    pub fn tts_enabled(&self, lang: Option<&str>) -> bool {
        match self.tts.languages.get(lang.unwrap_or("")) {
            Some(cfg) => cfg.enabled && !self.tts.model.is_empty() && !cfg.voice.is_empty(),
            None => false,
        }
    }

    pub fn details_enabled(&self, lang: Option<&str>) -> bool {
        self.details
            .languages
            .get(lang.unwrap_or(""))
            .is_some_and(|c| c.enabled)
    }

    pub fn details_languages(&self) -> Vec<String> {
        self.details
            .languages
            .keys()
            .filter(|l| self.details_enabled(Some(l)))
            .cloned()
            .collect()
    }

    pub fn supported_languages(&self) -> BTreeSet<String> {
        self.anki.decks.keys().cloned().collect()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read {0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("invalid config {0}: {1}")]
    Toml(PathBuf, toml::de::Error),
}

/// `ANKI_CLOZE_CONFIG`, else `<repo>/config.toml`. `.env` is read from the config file's directory and
/// never overrides variables that are already set.
pub fn load_settings(config_path: Option<&Path>) -> Result<Settings, ConfigError> {
    let cfg_path = match config_path {
        Some(p) => p.to_path_buf(),
        None => match std::env::var_os("ANKI_CLOZE_CONFIG").filter(|v| !v.is_empty()) {
            Some(p) => PathBuf::from(p),
            None => repo_root().join("config.toml"),
        },
    };
    let abs = if cfg_path.is_absolute() {
        cfg_path.clone()
    } else {
        std::env::current_dir()
            .map(|d| d.join(&cfg_path))
            .unwrap_or_else(|_| cfg_path.clone())
    };
    let abs = resolve(&abs);
    let root = abs
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(repo_root);
    let _ = dotenvy::from_path(root.join(".env"));
    let mut s: Settings = if abs.exists() {
        let text = std::fs::read_to_string(&abs).map_err(|e| ConfigError::Io(abs.clone(), e))?;
        toml::from_str(&text).map_err(|e| ConfigError::Toml(abs.clone(), e))?
    } else {
        Settings::default()
    };
    s.root = root;
    s.openrouter_api_key = std::env::var("OPENROUTER_API_KEY").unwrap_or_default();
    s.readwise_token = std::env::var("READWISE_TOKEN").unwrap_or_default();
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverso_and_unknown_sections_are_ignored() {
        let s: Settings = toml::from_str(
            "[reverso]\nenabled = true\nsession_file = \"x\"\n[whatever]\na = 1\n[anki.decks]\nfr = \"French\"\n",
        )
        .unwrap();
        assert_eq!(s.anki.decks.get("fr").map(String::as_str), Some("French"));
        assert_eq!(s.store.backup_keep, 20);
    }

    #[test]
    fn repo_config_toml_parses() {
        let p = repo_root().join("config.toml");
        if p.exists() {
            let text = std::fs::read_to_string(&p).unwrap();
            let s: Settings = toml::from_str(&text).unwrap();
            assert!(!s.anki.expected_fields.is_empty());
        }
    }
}
