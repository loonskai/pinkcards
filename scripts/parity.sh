#!/usr/bin/env bash
# Parity check: Python (FastAPI) vs Rust (Axum) backends on two copies of the same database and audio.
#
#   scripts/parity.sh [db_file] [audio_dir]
#
# Defaults: ./data/anki-cloze.db and ./data/audio. Neither is modified: each server gets its own copy
# in a temp directory, with config.toml and .env copied next to it. Ports: PY_PORT (8000), RUST_PORT (8001).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DB="${1:-$ROOT/data/anki-cloze.db}"
AUDIO="${2:-$ROOT/data/audio}"
PY_PORT="${PY_PORT:-8000}"
RUST_PORT="${RUST_PORT:-8001}"
WORK="$(mktemp -d -t pinkcards-parity)"

for port in "$PY_PORT" "$RUST_PORT"; do
  if lsof -iTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1; then
    echo "port $port is in use (set PY_PORT / RUST_PORT)" >&2
    exit 2
  fi
done

setup() { # <dir>
  mkdir -p "$1/data"
  cp "$ROOT/config.toml" "$1/"
  [ -f "$ROOT/.env" ] && cp "$ROOT/.env" "$1/"
  cp "$DB" "$1/data/anki-cloze.db"
  if [ -d "$AUDIO" ]; then cp -R "$AUDIO" "$1/data/audio"; else mkdir -p "$1/data/audio"; fi
}
setup "$WORK/py"
setup "$WORK/rs"

echo "building Rust server…"
cargo build --quiet --manifest-path "$ROOT/server/Cargo.toml"

PIDS=()
cleanup() {
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$WORK"
}
trap cleanup EXIT

ANKI_CLOZE_CONFIG="$WORK/py/config.toml" uv run --quiet --project "$ROOT/backend" \
  uvicorn app.api:app --app-dir "$ROOT/backend" --port "$PY_PORT" >"$WORK/py.log" 2>&1 &
PIDS+=($!)
ANKI_CLOZE_CONFIG="$WORK/rs/config.toml" "$ROOT/server/target/debug/anki-cloze" serve --port "$RUST_PORT" \
  >"$WORK/rs.log" 2>&1 &
PIDS+=($!)

wait_up() { # <port> <log>
  for _ in $(seq 1 100); do
    curl -sf "http://127.0.0.1:$1/api/jobs" >/dev/null 2>&1 && return 0
    sleep 0.2
  done
  echo "server on port $1 did not start:" >&2
  cat "$2" >&2
  exit 1
}
wait_up "$PY_PORT" "$WORK/py.log"
wait_up "$RUST_PORT" "$WORK/rs.log"

PATHS=(
  "/api/cards"
  "/api/cards?status=generated"
  "/api/cards?status=approved"
  "/api/cards?status=failed"
  "/api/cards?status=rejected"
  "/api/cards?status=sent"
  "/api/cards?status=exported"
  "/api/cards?flagged=true"
  "/api/notes/unsupported"
  "/api/settings"
  "/api/jobs"
  "/api/jobs?active=false"
)

FAIL=0
for p in "${PATHS[@]}"; do
  curl -s "http://127.0.0.1:$PY_PORT$p" >"$WORK/a.json"
  curl -s "http://127.0.0.1:$RUST_PORT$p" >"$WORK/b.json"
  if python3 - "$WORK/a.json" "$WORK/b.json" "$p" <<'EOF'
import json, sys
a, b = (json.load(open(f, encoding="utf-8")) for f in sys.argv[1:3])
path = sys.argv[3]
diffs = []
def walk(x, y, at):
    if len(diffs) >= 10:
        return
    if isinstance(x, dict) and isinstance(y, dict):
        for k in sorted(set(x) | set(y)):
            if k not in x: diffs.append(f"{at}.{k}: only in rust")
            elif k not in y: diffs.append(f"{at}.{k}: only in python")
            else: walk(x[k], y[k], f"{at}.{k}")
    elif isinstance(x, list) and isinstance(y, list):
        if len(x) != len(y):
            diffs.append(f"{at}: length {len(x)} (python) vs {len(y)} (rust)")
        for i, (u, v) in enumerate(zip(x, y)):
            walk(u, v, f"{at}[{i}]")
    elif x != y or type(x) is not type(y):
        diffs.append(f"{at}: python={json.dumps(x, ensure_ascii=False)[:120]} rust={json.dumps(y, ensure_ascii=False)[:120]}")
walk(a, b, "$")
n = len(a) if isinstance(a, list) else len(a.get("values", a)) if isinstance(a, dict) else 1
if diffs:
    print(f"DIFF  {path}")
    for d in diffs: print("      " + d)
    sys.exit(1)
print(f"same  {path}  ({n} items)")
EOF
  then :; else FAIL=1; fi
done

if [ "$FAIL" = 0 ]; then echo "parity: no differences"; else echo "parity: DIFFERENCES FOUND"; fi
exit "$FAIL"
