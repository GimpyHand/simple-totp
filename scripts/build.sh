#!/usr/bin/env bash
# Release build → single portable binary in dist/ (icons and UI assets are embedded).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="$ROOT/dist"
TARGET_DIR="$ROOT/target"
export CARGO_TARGET_DIR="$TARGET_DIR"
unset CARGO_TERM_PROGRESS_WHEN CARGO_TERM_PROGRESS_WIDTH
LINUX_TARGET="${LINUX_TARGET:-x86_64-unknown-linux-gnu}"
WINDOWS_TARGET="${WINDOWS_TARGET:-x86_64-pc-windows-gnu}"
BUILD_WINDOWS="${BUILD_WINDOWS:-1}"

cd "$ROOT"

echo "Building Linux binary ($LINUX_TARGET, release-small — ~2–3 min)..."
if ! rustup target list --installed | grep -q "^${LINUX_TARGET}$"; then
    rustup target add "$LINUX_TARGET"
fi
cargo build --profile release-small --target "$LINUX_TARGET"

mkdir -p "$DIST"
cp "target/$LINUX_TARGET/release-small/otp" "$DIST/usb-otp"
chmod +x "$DIST/usb-otp"

if [[ "$BUILD_WINDOWS" == "1" ]]; then
    echo "Building Windows binary ($WINDOWS_TARGET)..."
    if rustup target list --installed | grep -q "^${WINDOWS_TARGET}$"; then
        if cargo build --profile release-small --target "$WINDOWS_TARGET" 2>/dev/null; then
            cp "target/$WINDOWS_TARGET/release-small/otp.exe" "$DIST/usb-otp.exe"
            echo "Windows: $DIST/usb-otp.exe"
        else
            echo "Warning: Windows cross-compile failed (install mingw-w64 to enable)."
        fi
    else
        if rustup target add "$WINDOWS_TARGET" 2>/dev/null \
            && cargo build --profile release-small --target "$WINDOWS_TARGET" 2>/dev/null; then
            cp "target/$WINDOWS_TARGET/release-small/otp.exe" "$DIST/usb-otp.exe"
            echo "Windows: $DIST/usb-otp.exe"
        else
            echo "Warning: Windows target unavailable — Linux binary only."
        fi
    fi
fi

echo ""
echo "Portable Linux app: $DIST/usb-otp"
echo ""
echo "Copy that one file anywhere and run it. On first use it creates vault/vault.enc beside the binary."
echo ""
echo "Update an existing folder (keeps vault): ./scripts/install.sh /path/to/app-folder"
echo "Dev debug build: ./scripts/build-dev.sh"
