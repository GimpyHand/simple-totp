#!/usr/bin/env bash
# First-time project setup after cloning. Safe to run multiple times.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

chmod +x scripts/*.sh packaging/run-linux.sh 2>/dev/null || true
chmod +x .cargo/*.sh 2>/dev/null || true

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust is not installed."
    echo "Install from https://rustup.rs then re-run: ./scripts/setup.sh"
    exit 1
fi

echo "==> Toolchain"
"$ROOT/scripts/setup-toolchain.sh"

echo ""
echo "==> Tests"
unset CARGO_TERM_PROGRESS_WHEN CARGO_TERM_PROGRESS_WIDTH
cargo test

echo ""
echo "Setup complete."
echo "  Develop:  ./scripts/build-dev.sh && ./target/debug/otp"
echo "  USB pkg:  ./scripts/build-usb.sh"
echo "  Deploy:   USB_DEST=/path/to/usb/otp ./scripts/deploy-usb.sh"
