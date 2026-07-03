#!/usr/bin/env bash
# One-step: optional source sync → release build → deploy to your USB app folder.
# Never touches vault/vault.enc. Paths come from scripts/deploy.config or prompts.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=load-deploy-config.sh
source "$ROOT/scripts/load-deploy-config.sh"
deploy_config_init "$ROOT" require_usb

SOURCE_DIR="$DEPLOY_REPO_ROOT"
BUILD_DIR="$(cd "$BUILD_DIR" && pwd)"
USB_APP="$(cd "$USB_APP" && pwd)"

if [[ "$BUILD_DIR" != "$SOURCE_DIR" ]]; then
    echo "==> Sync: $SOURCE_DIR → $BUILD_DIR"
    rsync -a \
        --exclude target \
        --exclude 'vault/' \
        --exclude 'usb-otp/vault/' \
        --exclude 'scripts/deploy.config' \
        "$SOURCE_DIR/" "$BUILD_DIR/"
else
    echo "==> Build in repo: $BUILD_DIR"
fi

echo "==> Build + deploy → $USB_APP"
cd "$BUILD_DIR"
USB_DEST="$USB_APP" ./scripts/deploy-usb.sh

echo ""
echo "Done. Launch: $USB_APP/usb-otp"
