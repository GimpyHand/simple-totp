#!/usr/bin/env bash
# Fast debug build and run (typically under 30s after first compile).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CARGO_TARGET_DIR="$ROOT/target"
# Broken if set without CARGO_TERM_PROGRESS_WIDTH (common in some shells).
unset CARGO_TERM_PROGRESS_WHEN CARGO_TERM_PROGRESS_WIDTH

cd "$ROOT"

if ! command -v gcc >/dev/null 2>&1 && ! ls "$ROOT"/zig-x86_64-linux-*/zig >/dev/null 2>&1; then
    echo "No C compiler found. Run: ./scripts/setup-toolchain.sh"
    exit 1
fi

echo "Building (debug)..."
cargo build "$@"

echo ""
echo "Run: $ROOT/target/debug/otp"
