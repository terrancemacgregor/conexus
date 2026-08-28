#!/usr/bin/env bash
# Opens the project database in DBeaver, as a real connection, not just a file.
#
# Two things used to go wrong:
#   1. conexus.sqlite did not exist yet, because only the library creates it.
#   2. "open -a DBeaver <file>" hands DBeaver a file it does nothing useful with.
#
# This script creates the database if it is missing, then starts DBeaver with a
# SQLite connection string so the database opens and connects.

set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DB_PATH="$PROJECT_ROOT/conexus.sqlite"
CONNECTION_NAME="conexus (ebedded-dictionary)"
DBEAVER_APP="/Applications/DBeaver.app"
DBEAVER_BIN="$DBEAVER_APP/Contents/MacOS/dbeaver"

if [ ! -d "$DBEAVER_APP" ]; then
  echo "DBeaver is not installed at $DBEAVER_APP" >&2
  echo "Install it with: brew install --cask dbeaver-community" >&2
  exit 1
fi

if [ ! -f "$DB_PATH" ]; then
  echo "No database yet at $DB_PATH - creating it."
  if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo is not on the PATH, so the database cannot be created." >&2
    exit 1
  fi
  (cd "$PROJECT_ROOT" && cargo run --quiet --example init_db -- "$DB_PATH")
fi

# An earlier version of this button filed the connection under a "Projects"
# folder in the Database Navigator, where it sat collapsed and out of sight.
# DBeaver only reads the folder setting when it first creates the connection,
# so lift the connection back to the top of the tree here. DBeaver rewrites this
# file when it closes, so only touch it while DBeaver is not running.
DATA_SOURCES="$HOME/Library/DBeaverData/workspace6/General/.dbeaver/data-sources.json"
if [ -f "$DATA_SOURCES" ] && ! pgrep -f "DBeaver.app/Contents/MacOS/dbeaver" >/dev/null; then
  python3 - "$DATA_SOURCES" "$CONNECTION_NAME" <<'PY' || true
import json, sys
path, name = sys.argv[1], sys.argv[2]
with open(path) as f:
    data = json.load(f)
moved = False
for conn in data.get("connections", {}).values():
    if conn.get("name") == name and conn.pop("folder", None) is not None:
        moved = True
if moved:
    with open(path, "w") as f:
        json.dump(data, f, indent="\t")
PY
fi

echo "Opening $DB_PATH in DBeaver."

# Run the binary, not "open -a". macOS drops --args when the app is already
# running, so "open -a" only brought DBeaver to the front and opened nothing.
# The binary hands the arguments to the running instance.
"$DBEAVER_BIN" \
  -con "driver=sqlite|database=$DB_PATH|name=$CONNECTION_NAME|create=true|save=true|connect=true" \
  >/dev/null 2>&1 &

# Bring the window forward.
sleep 1
open -a "$DBEAVER_APP"
