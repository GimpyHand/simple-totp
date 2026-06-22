#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ZIG_VERSION="0.16.0"
ZIG_DIR="$ROOT/zig-x86_64-linux-$ZIG_VERSION"
CONFIG="$ROOT/.cargo/config.toml"

cd "$ROOT"

if command -v gcc >/dev/null 2>&1 || command -v cc >/dev/null 2>&1; then
    echo "System C compiler found — using gcc (no Zig required)."
    if [[ -f "$CONFIG" ]]; then
        rm -f "$CONFIG"
        echo "Removed $CONFIG (gcc will be used instead of Zig)."
    fi
    exit 0
fi

echo "No gcc found. Setting up Zig as portable C compiler..."

if [[ ! -x "$ZIG_DIR/zig" ]]; then
    ARCHIVE="zig-x86_64-linux-$ZIG_VERSION.tar.xz"
    URL="https://ziglang.org/download/$ZIG_VERSION/$ARCHIVE"
    echo "Downloading $URL ..."
    curl -fsSL "$URL" -o "/tmp/$ARCHIVE"
    tar -xf "/tmp/$ARCHIVE" -C "$ROOT"
    rm -f "/tmp/$ARCHIVE"
fi

cp "$ROOT/.cargo/config.toml.example" "$CONFIG"
chmod +x "$ROOT/.cargo/"*.sh

echo "Zig toolchain ready at $ZIG_DIR"
echo "Config written to $CONFIG"
