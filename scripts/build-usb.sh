#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/usb-otp"
TARGET_DIR="$ROOT/target"
export CARGO_TARGET_DIR="$TARGET_DIR"
unset CARGO_TERM_PROGRESS_WHEN CARGO_TERM_PROGRESS_WIDTH
LINUX_TARGET="${LINUX_TARGET:-x86_64-unknown-linux-gnu}"
WINDOWS_TARGET="${WINDOWS_TARGET:-x86_64-pc-windows-gnu}"

cd "$ROOT"

echo "Building Linux binary ($LINUX_TARGET, release-small — expect ~2–3 min, quiet during link)..."
if ! rustup target list --installed | grep -q "^${LINUX_TARGET}$"; then
    echo "Adding Rust target $LINUX_TARGET..."
    rustup target add "$LINUX_TARGET"
fi
cargo build --profile release-small --target "$LINUX_TARGET"

echo "Building Windows binary ($WINDOWS_TARGET)..."
WINDOWS_BUILT=0
if rustup target list --installed | grep -q "^${WINDOWS_TARGET}$"; then
    if cargo build --profile release-small --target "$WINDOWS_TARGET" 2>/dev/null; then
        WINDOWS_BUILT=1
    else
        echo "Warning: Windows cross-compile failed. Install mingw-w64 and retry."
    fi
else
    if rustup target add "$WINDOWS_TARGET" 2>/dev/null && cargo build --profile release-small --target "$WINDOWS_TARGET" 2>/dev/null; then
        WINDOWS_BUILT=1
    else
        echo "Warning: Windows target unavailable. Linux binary only."
    fi
fi

rm -rf "$OUT"
mkdir -p "$OUT/bin" "$OUT/vault"

cp "target/$LINUX_TARGET/release-small/otp" "$OUT/usb-otp"
if [[ "$WINDOWS_BUILT" -eq 1 ]]; then
    cp "target/$WINDOWS_TARGET/release-small/otp.exe" "$OUT/bin/otp-windows.exe"
else
    echo "Placeholder: build otp-windows.exe on Windows with: cargo build --release" > "$OUT/bin/BUILD-WINDOWS.txt"
fi

cp "$ROOT/packaging/run-linux.sh" "$OUT/run-linux.sh"
cp "$ROOT/packaging/run-windows.bat" "$OUT/run-windows.bat"
cp "$ROOT/packaging/README.txt" "$OUT/README.txt"
cp "$ROOT/packaging/icon.svg" "$OUT/icon.svg"

chmod +x "$OUT/run-linux.sh" "$OUT/usb-otp"

if [[ -x "$ROOT/scripts/build-android.sh" ]] && [[ -x "${JAVA_HOME:-$ROOT/.toolchain/jdk-17}/bin/java" ]]; then
    echo "Building Android APK..."
    if "$ROOT/scripts/build-android.sh" "$OUT/bin"; then
        echo "Android APK included."
    else
        echo "Warning: Android build failed. Run ./scripts/setup-android-toolchain.sh then ./scripts/build-android.sh"
    fi
else
    echo "Note: Android APK not built. Run ./scripts/setup-android-toolchain.sh && ./scripts/build-android.sh"
fi

echo ""
echo "USB package ready at: $OUT"
echo ""
echo "Run this build:"
echo "  $OUT/usb-otp"
echo ""
echo "Note: target/debug/otp is NOT updated by this script."
echo "For local development, use: ./scripts/build-dev.sh && ./target/debug/otp"
if [[ "$WINDOWS_BUILT" -eq 0 ]]; then
    echo "Note: Windows binary not included. On a Windows machine, run:"
    echo "  cargo build --profile release-small"
    echo "  copy target\\release-small\\otp.exe usb-otp\\bin\\otp-windows.exe"
fi
echo "Copy the usb-otp/ folder to your USB drive."
