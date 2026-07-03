#!/usr/bin/env bash
# Sync Gimpy (exFAT) source → ext4 build copy, build, optionally run.
set -euo pipefail

GIMPY="${GIMPY:-/media/alex/Gimpy Files/Code/otp}"
EXT4="${EXT4:-/home/alex/code/otp}"

if [[ ! -d "$GIMPY" ]]; then
    echo "Gimpy source not found: $GIMPY" >&2
    exit 1
fi

mkdir -p "$EXT4"
echo "Syncing $GIMPY → $EXT4"
rsync -a --exclude target "$GIMPY/" "$EXT4/"

cd "$EXT4"
echo "Building (debug)..."
cargo build "$@"

echo ""
echo "Built: $EXT4/target/debug/otp"
echo "Run:   $EXT4/target/debug/otp"
echo ""
echo "Note: double-clicking usb-otp on the USB stick uses the packaged binary,"
echo "      not target/debug/otp. Deploy with: USB_DEST=\"$GIMPY\" ./scripts/deploy-usb.sh"

if [[ "${RUN:-0}" == "1" ]]; then
    exec "$EXT4/target/debug/otp"
fi
