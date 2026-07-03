#!/usr/bin/env bash
# Sync repo → optional fast build copy, debug build, optionally run.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=load-deploy-config.sh
source "$ROOT/scripts/load-deploy-config.sh"
deploy_config_init "$ROOT" 0

SOURCE_DIR="$DEPLOY_REPO_ROOT"
BUILD_DIR="$(cd "$BUILD_DIR" && pwd)"

if [[ "$BUILD_DIR" != "$SOURCE_DIR" ]]; then
    echo "Syncing $SOURCE_DIR → $BUILD_DIR"
    rsync -a \
        --exclude target \
        --exclude 'vault/' \
        --exclude 'usb-otp/vault/' \
        --exclude 'scripts/deploy.config' \
        "$SOURCE_DIR/" "$BUILD_DIR/"
else
    echo "Building in $BUILD_DIR"
fi

cd "$BUILD_DIR"
echo "Building (debug)..."
cargo build "$@"

echo ""
echo "Built: $BUILD_DIR/target/debug/otp"
echo "Run:   $BUILD_DIR/target/debug/otp"
echo "Update USB app (never touches vault): ./scripts/update-usb.sh"

if [[ "${RUN:-0}" == "1" ]]; then
    exec "$BUILD_DIR/target/debug/otp"
fi
