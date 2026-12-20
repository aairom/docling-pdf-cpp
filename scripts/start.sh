#!/usr/bin/env bash
# Start the local viewer detached and print its URL: it serves output/ (the HTML reports written by the demos)
# and accepts PDF uploads (scripts/viewer_server.py, Python standard library only).
# Configuration comes from .env (see .env.example): APP_HOST, APP_PORT, VIEWER_MAX_UPLOAD_MB, VIEWER_TIMEOUT_S,
# VIEWER_DEMO_BIN and the optional APP_START_CMD. "/" opens output/index.html, written by scripts/make_index.sh.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# Load .env without executing it; variables already set in the environment win.
_ENV_HOST="${APP_HOST:-}"; _ENV_PORT="${APP_PORT:-}"; _ENV_CMD="${APP_START_CMD:-}"
if [ -f .env ]; then set -a; . ./.env; set +a; fi
[ -z "$_ENV_HOST" ] || APP_HOST="$_ENV_HOST"
[ -z "$_ENV_PORT" ] || APP_PORT="$_ENV_PORT"
[ -z "$_ENV_CMD" ] || APP_START_CMD="$_ENV_CMD"

APP_HOST="${APP_HOST:-127.0.0.1}"
APP_PORT="${APP_PORT:-8765}"
export APP_HOST APP_PORT   # the viewer server reads its bind address from the environment
mkdir -p "$ROOT/output"
# The landing page of the viewer: lists every report of output/. Rebuilt on each start, so "/" is never a file listing.
"$ROOT/scripts/make_index.sh" "$ROOT/output" >/dev/null
APP_START_CMD="${APP_START_CMD:-python3 $ROOT/scripts/viewer_server.py}"
if [ "$APP_PORT" = "5000" ] && [ "$(uname -s)" = "Darwin" ]; then
  echo "ERROR: port 5000 is reserved for AirDrop on macOS; choose another APP_PORT" >&2; exit 1
fi

RUN_DIR="$ROOT/.run"; PID_FILE="$RUN_DIR/app.pid"; LOG_FILE="$RUN_DIR/app.log"
mkdir -p "$RUN_DIR"

if [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
  echo "Already running (pid $(cat "$PID_FILE")): http://$APP_HOST:$APP_PORT"; exit 0
fi

nohup bash -c "$APP_START_CMD" >"$LOG_FILE" 2>&1 &
echo $! > "$PID_FILE"
sleep 1
if ! kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
  echo "ERROR: application exited immediately; see $LOG_FILE" >&2; rm -f "$PID_FILE"; exit 1
fi
echo "Application started (pid $(cat "$PID_FILE"))"
echo "URL: http://$APP_HOST:$APP_PORT"
echo "Logs: $LOG_FILE"
