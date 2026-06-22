#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/usb-otp"
TARGET_DIR="$ROOT/target"
export CARGO_TARGET_DIR="$TARGET_DIR"
LINUX_TARGET="${LINUX_TARGET:-x86_64-unknown-linux-gnu}"
WINDOWS_TARGET="${WINDOWS_TARGET:-x86_64-pc-windows-gnu}"

cd "$ROOT"

echo "Building Linux binary ($LINUX_TARGET)..."
if ! rustup target list --installed | grep -q "^${LINUX_TARGET}$"; then
    echo "Adding Rust target $LINUX_TARGET..."
    rustup target add "$LINUX_TARGET"
fi
cargo build --release --target "$LINUX_TARGET"

echo "Building Windows binary ($WINDOWS_TARGET)..."
WINDOWS_BUILT=0
if rustup target list --installed | grep -q "^${WINDOWS_TARGET}$"; then
    if cargo build --release --target "$WINDOWS_TARGET" 2>/dev/null; then
        WINDOWS_BUILT=1
    else
        echo "Warning: Windows cross-compile failed. Install mingw-w64 and retry."
    fi
else
    if rustup target add "$WINDOWS_TARGET" 2>/dev/null && cargo build --release --target "$WINDOWS_TARGET" 2>/dev/null; then
        WINDOWS_BUILT=1
    else
        echo "Warning: Windows target unavailable. Linux binary only."
    fi
fi

rm -rf "$OUT"
mkdir -p "$OUT/bin" "$OUT/vault"

cp "target/$LINUX_TARGET/release/otp" "$OUT/bin/otp-linux"
if [[ "$WINDOWS_BUILT" -eq 1 ]]; then
    cp "target/$WINDOWS_TARGET/release/otp.exe" "$OUT/bin/otp-windows.exe"
else
    echo "Placeholder: build otp-windows.exe on Windows with: cargo build --release" > "$OUT/bin/BUILD-WINDOWS.txt"
fi

cp "$ROOT/packaging/run-linux.sh" "$OUT/run-linux.sh"
cp "$ROOT/packaging/run-windows.bat" "$OUT/run-windows.bat"
cp "$ROOT/packaging/README.txt" "$OUT/README.txt"

chmod +x "$OUT/run-linux.sh" "$OUT/bin/otp-linux"

echo ""
echo "USB package ready at: $OUT"
if [[ "$WINDOWS_BUILT" -eq 0 ]]; then
    echo "Note: Windows binary not included. On a Windows machine, run:"
    echo "  cargo build --release"
    echo "  copy target\\release\\otp.exe usb-otp\\bin\\otp-windows.exe"
fi
echo "Copy the usb-otp/ folder to your USB drive."
