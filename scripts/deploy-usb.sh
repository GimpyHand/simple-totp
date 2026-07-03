#!/usr/bin/env bash
# Copy release binary + packaging to the USB app folder.
# NEVER reads or writes vault/vault.enc — not even backup/restore.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/usb-otp"
USB_DEST="${USB_DEST:-${1:-}}"

usage() {
    cat >&2 <<EOF
Usage: USB_DEST=/path/to/otp $0
   or: $0 /path/to/otp

Updates only the app binary and launcher files.
vault/vault.enc is never touched.

Optional:
  SKIP_BUILD=1   Reuse an existing usb-otp/ package (skip cargo build)
EOF
    exit 1
}

[[ -n "$USB_DEST" ]] || usage

cd "$ROOT"

if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
    "$ROOT/scripts/build-usb.sh"
fi

if [[ ! -f "$SRC/usb-otp" ]]; then
    echo "Missing $SRC/usb-otp — run ./scripts/build-usb.sh first." >&2
    exit 1
fi

if [[ ! -d "$USB_DEST" ]]; then
    echo "Destination not found: $USB_DEST" >&2
    exit 1
fi

VAULT_FILE="$USB_DEST/vault/vault.enc"
VAULT_SIZE=""
VAULT_MTIME=""
if [[ -f "$VAULT_FILE" ]]; then
    VAULT_SIZE="$(stat -c '%s' "$VAULT_FILE")"
    VAULT_MTIME="$(stat -c '%Y' "$VAULT_FILE")"
    echo "Vault present ($(stat -c '%s bytes' "$VAULT_FILE")) — will not be modified"
fi

mkdir -p "$USB_DEST/bin"

cp "$SRC/usb-otp" "$USB_DEST/usb-otp"
cp -r "$SRC/bin/"* "$USB_DEST/bin/" 2>/dev/null || true
cp "$SRC/run-linux.sh" "$SRC/run-windows.bat" "$SRC/README.txt" "$USB_DEST/"
cp "$SRC/icon.svg" "$USB_DEST/icon.svg" 2>/dev/null || cp "$ROOT/packaging/icon.svg" "$USB_DEST/icon.svg"

chmod +x "$USB_DEST/run-linux.sh" "$USB_DEST/usb-otp" 2>/dev/null || true

rm -f "$USB_DEST/USB OTP.desktop" "$USB_DEST/install-launcher.sh" "$USB_DEST/bin/otp-linux"

if [[ -f "$VAULT_FILE" ]]; then
    NOW_SIZE="$(stat -c '%s' "$VAULT_FILE")"
    NOW_MTIME="$(stat -c '%Y' "$VAULT_FILE")"
    if [[ "$NOW_SIZE" != "$VAULT_SIZE" || "$NOW_MTIME" != "$VAULT_MTIME" ]]; then
        echo "error: vault/vault.enc changed during deploy — aborting" >&2
        exit 1
    fi
    echo "Vault verified unchanged"
fi

echo ""
echo "Deployed to: $USB_DEST"
echo "Launch: $USB_DEST/usb-otp"
