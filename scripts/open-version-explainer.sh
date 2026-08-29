#!/usr/bin/env bash
# Opens the fixed HTML page that explains how Conexus versions work.
set -euo pipefail
PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PAGE="$PROJECT_ROOT/docs/test-reports/how-versions-work.html"
if [ ! -f "$PAGE" ]; then
  echo "Missing $PAGE" >&2
  exit 1
fi
open "$PAGE"
