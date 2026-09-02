#!/usr/bin/env bash
# Start the conexus test page and open it in Chrome.
# If a server is already running, reuse it instead of starting a second one.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STATE="$HERE/.server"
PIDFILE="$STATE/pid"
URLFILE="$STATE/url"
LOGFILE="$STATE/server.log"
mkdir -p "$STATE"

# A server is only reusable if it is running, answering, AND serving this
# folder. A server left over from an older path of this project answers health
# checks but cannot find its own files, so check the folder it reports.
alive() {
  [ -f "$PIDFILE" ] && [ -f "$URLFILE" ] || return 1
  kill -0 "$(cat "$PIDFILE")" 2>/dev/null || return 1
  local health
  health="$(curl -fsS --max-time 2 "$(cat "$URLFILE")health" 2>/dev/null)" || return 1
  [ "$(printf '%s' "$health" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("here",""))' 2>/dev/null)" = "$HERE" ]
}

stop_stale() {
  [ -f "$PIDFILE" ] || return 0
  kill "$(cat "$PIDFILE")" 2>/dev/null || true
  rm -f "$PIDFILE" "$URLFILE"
}

if alive; then
  URL="$(cat "$URLFILE")"
  echo "reusing server at $URL"
else
  stop_stale
  : > "$LOGFILE"
  nohup python3 "$HERE/server.py" > "$STATE/url.tmp" 2>"$LOGFILE" < /dev/null &
  PID=$!
  disown "$PID" 2>/dev/null || true
  echo "$PID" > "$PIDFILE"

  URL=""
  for _ in $(seq 1 50); do
    URL="$(head -n 1 "$STATE/url.tmp" 2>/dev/null || true)"
    [ -n "$URL" ] && break
    sleep 0.1
  done

  if [ -z "$URL" ]; then
    echo "server failed to start; see $LOGFILE" >&2
    cat "$LOGFILE" >&2 || true
    exit 1
  fi

  echo "$URL" > "$URLFILE"
  echo "started server at $URL (pid $PID)"
fi

open -a "Google Chrome" "$URL" 2>/dev/null || open "$URL"
echo "$URL"
