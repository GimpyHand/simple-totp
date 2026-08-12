#!/usr/bin/env bash
# Build + install to local app folder (default: ~/code/otp-app).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_DIR="${APP_DIR:-$HOME/code/otp-app}"

"$ROOT/scripts/build.sh"
"$ROOT/scripts/install.sh" "$APP_DIR"
