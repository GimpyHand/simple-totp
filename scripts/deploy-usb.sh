#!/usr/bin/env bash
# Build (optional) and copy the portable package to a USB folder.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/usb-otp"
USB_DEST="${USB_DEST:-${1:-}}"

usage() {
    echo "Usage: USB_DEST=/path/to/otp $0" >&2
    echo "   or: $0 /path/to/otp" >&2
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
    echo "Create the folder or plug in your USB drive, then retry." >&2
    exit 1
fi

VAULT_BACKUP=""
if [[ -f "$USB_DEST/vault/vault.enc" ]]; then
    VAULT_BACKUP="$(mktemp)"
    cp "$USB_DEST/vault/vault.enc" "$VAULT_BACKUP"
    echo "Preserving existing vault/vault.enc"
fi

mkdir -p "$USB_DEST/bin" "$USB_DEST/vault"

cp "$SRC/usb-otp" "$USB_DEST/usb-otp"
cp -r "$SRC/bin/"* "$USB_DEST/bin/" 2>/dev/null || true
cp "$SRC/run-linux.sh" "$SRC/run-windows.bat" "$SRC/README.txt" "$USB_DEST/"
cp "$SRC/icon.svg" "$USB_DEST/icon.svg" 2>/dev/null || cp "$ROOT/packaging/icon.svg" "$USB_DEST/icon.svg"

chmod +x "$USB_DEST/run-linux.sh" "$USB_DEST/usb-otp" 2>/dev/null || true

# Remove obsolete files from older package layouts.
rm -f "$USB_DEST/USB OTP.desktop" "$USB_DEST/install-launcher.sh" "$USB_DEST/bin/otp-linux"

if [[ -n "$VAULT_BACKUP" ]]; then
    cp "$VAULT_BACKUP" "$USB_DEST/vault/vault.enc"
    rm -f "$VAULT_BACKUP"
fi

echo ""
echo "Deployed to: $USB_DEST"
echo "Linux: double-click usb-otp in your file manager"
