#!/usr/bin/env bash
# Copy the release binary into an app folder. Never touches vault/vault.enc.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/dist/usb-otp"
DEST="${1:-${APP_DIR:-}}"

usage() {
    cat >&2 <<EOF
Usage: $0 /path/to/app-folder

Copies dist/usb-otp into the folder. Existing vault/vault.enc is never modified.

Examples:
  $0 "/media/alex/Gimpy Files/otp"
  $0 "$HOME/code/otp-app"

Build first: ./scripts/build.sh
EOF
    exit 1
}

[[ -n "$DEST" ]] || usage

if [[ ! -f "$SRC" ]]; then
    echo "Missing $SRC — run ./scripts/build.sh first." >&2
    exit 1
fi

mkdir -p "$DEST"
DEST="$(cd "$DEST" && pwd)"

VAULT_FILE="$DEST/vault/vault.enc"
VAULT_SIZE=""
VAULT_MTIME=""
if [[ -f "$VAULT_FILE" ]]; then
    VAULT_SIZE="$(stat -c '%s' "$VAULT_FILE")"
    VAULT_MTIME="$(stat -c '%Y' "$VAULT_FILE")"
    echo "Vault present — will not be modified"
fi

cp "$SRC" "$DEST/usb-otp"
chmod +x "$DEST/usb-otp"

if [[ -f "$VAULT_FILE" ]]; then
    NOW_SIZE="$(stat -c '%s' "$VAULT_FILE")"
    NOW_MTIME="$(stat -c '%Y' "$VAULT_FILE")"
    if [[ "$NOW_SIZE" != "$VAULT_SIZE" || "$NOW_MTIME" != "$VAULT_MTIME" ]]; then
        echo "error: vault/vault.enc changed during install — aborting" >&2
        exit 1
    fi
fi

echo "Installed: $DEST/usb-otp"
echo "Launch:    $DEST/usb-otp"
