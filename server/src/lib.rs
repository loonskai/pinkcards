//! anki-cloze: Kindle/Zotero/Sheets highlights → Anki cloze cards (Rust port of the FastAPI backend).

pub mod api;
pub mod cli;
pub mod config;
pub mod dedup;
pub mod error;
pub mod generator;
pub mod http;
pub mod jobs;
pub mod models;
pub mod py;
pub mod service;
pub mod sinks;
pub mod sources;
pub mod status;
pub mod store;
pub mod tts;
pub mod user_settings;
