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

echo "Opening $DB_PATH in DBeaver."

# Run the binary, not "open -a". macOS drops --args when the app is already
# running, so "open -a" only brought DBeaver to the front and opened nothing.
# The binary hands the arguments to the running instance.
#
# No folder= here: the connection sits at the top of the Database Navigator
# instead of hiding inside a collapsed folder.
"$DBEAVER_BIN" \
  -con "driver=sqlite|database=$DB_PATH|name=$CONNECTION_NAME|create=true|save=true|connect=true|openConsole=true" \
  >/dev/null 2>&1 &

# Bring the window forward.
sleep 1
open -a "$DBEAVER_APP"
