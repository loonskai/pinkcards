CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,   -- JSON-encoded value
    updated_at TEXT NOT NULL
);
