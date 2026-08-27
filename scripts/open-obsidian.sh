#!/bin/bash
# Opens this project's Obsidian vault by a unique vault ID.
# Folder-name vault=docs is not unique, open -a Obsidian "./docs" hangs, and
# vaults on the external drive cannot be opened with obsidian://open?path=.
#
# Obsidian reads its vault list once at launch and rewrites it on quit.
# A line written into obsidian.json while Obsidian is running is invisible to
# that instance ("Vault not found") and gets wiped when it quits. So this
# script never trusts a registration it did not make after Obsidian was
# actually closed. First press may quit Obsidian, write the list, then open.
# After that the vault is in the list Obsidian loaded, and a press just opens.

set -e

PROJECT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
OBSIDIAN_CONFIG="$HOME/Library/Application Support/obsidian/obsidian.json"

vault_dir() {
    for rel in docs notes vault .; do
        if [ -d "$PROJECT_DIR/$rel/.obsidian" ]; then
            if [ "$rel" = "." ]; then
                echo "$PROJECT_DIR"
            else
                echo "$PROJECT_DIR/$rel"
            fi
            return 0
        fi
    done
    return 1
}

DOCS_DIR="$(vault_dir)" || {
    echo "No Obsidian vault in $PROJECT_DIR (missing .obsidian folder)."
    exit 1
}

ID_FILE="$DOCS_DIR/.obsidian/.vault-id"
BOUND_FILE="$DOCS_DIR/.obsidian/.vault-bound"
if [ -f "$ID_FILE" ]; then
    VAULT_ID="$(tr -d '[:space:]' < "$ID_FILE")"
else
    VAULT_ID="$(python3 -c 'import secrets; print(secrets.token_hex(8))')"
    printf '%s\n' "$VAULT_ID" > "$ID_FILE"
fi

register_vault() {
    python3 - "$OBSIDIAN_CONFIG" "$VAULT_ID" "$DOCS_DIR" <<'PY'
import json, os, sys, time

config_path, vault_id, docs_dir = sys.argv[1], sys.argv[2], sys.argv[3]
config = {"vaults": {}}
if os.path.exists(config_path):
    with open(config_path) as f:
        config = json.load(f)
config.setdefault("vaults", {})

for v in config["vaults"].values():
    if isinstance(v, dict):
        v["open"] = False

vault = config["vaults"].setdefault(vault_id, {})
vault["path"] = docs_dir
vault["ts"] = int(time.time() * 1000)

os.makedirs(os.path.dirname(config_path), exist_ok=True)
with open(config_path, "w") as f:
    json.dump(config, f, indent=2)
PY
}

is_registered() {
    python3 - "$OBSIDIAN_CONFIG" "$VAULT_ID" "$DOCS_DIR" <<'PY'
import json, os, sys

config_path, vault_id, docs_dir = sys.argv[1], sys.argv[2], sys.argv[3]
if not os.path.exists(config_path):
    sys.exit(1)
with open(config_path) as f:
    config = json.load(f)
vault = config.get("vaults", {}).get(vault_id)
sys.exit(0 if vault and vault.get("path") == docs_dir else 1)
PY
}

quit_obsidian() {
    if ! pgrep -x Obsidian >/dev/null; then
        return 0
    fi
    osascript -e 'quit app "Obsidian"' || true
    for _ in $(seq 1 60); do
        pgrep -x Obsidian >/dev/null || return 0
        sleep 0.5
    done
    killall Obsidian 2>/dev/null || true
    for _ in $(seq 1 20); do
        pgrep -x Obsidian >/dev/null || return 0
        sleep 0.3
    done
}

# Only skip the quit/register dance when THIS script has already bound the
# vault after Obsidian was closed. A row we wrote while Obsidian was running
# does not count.
if ! is_registered || [ ! -f "$BOUND_FILE" ]; then
    quit_obsidian
    register_vault
    printf '%s\n' "$VAULT_ID" > "$BOUND_FILE"
fi

open "obsidian://open?vault=$VAULT_ID"