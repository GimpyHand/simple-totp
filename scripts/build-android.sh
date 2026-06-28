#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_DIR="$ROOT/android"
OUT_DIR="${1:-$ROOT/usb-otp/bin}"
TOOLCHAIN="$ROOT/.toolchain"

export JAVA_HOME="${JAVA_HOME:-$TOOLCHAIN/jdk-17}"
export ANDROID_HOME="${ANDROID_HOME:-$TOOLCHAIN/android-sdk}"
export PATH="$JAVA_HOME/bin:$PATH"

if [[ ! -x "$JAVA_HOME/bin/java" ]]; then
    echo "Missing JDK at $JAVA_HOME"
    echo "Run: ./scripts/setup-android-toolchain.sh"
    exit 1
fi

if [[ ! -d "$ANDROID_HOME/cmdline-tools/latest" ]]; then
    echo "Missing Android SDK at $ANDROID_HOME"
    echo "Run: ./scripts/setup-android-toolchain.sh"
    exit 1
fi

cd "$ANDROID_DIR"
./gradlew assembleRelease

mkdir -p "$OUT_DIR"
APK_SRC="$ANDROID_DIR/app/build/outputs/apk/release/app-release-unsigned.apk"
APK_DST="$OUT_DIR/usb-otp-android.apk"

KEYSTORE="$TOOLCHAIN/usb-otp-release.keystore"
if [[ ! -f "$KEYSTORE" ]]; then
    echo "Creating local signing keystore at $KEYSTORE (not for Play Store)"
    "$JAVA_HOME/bin/keytool" -genkeypair -v \
        -keystore "$KEYSTORE" \
        -storepass usb-otp-local \
        -keypass usb-otp-local \
        -alias usb-otp \
        -keyalg RSA -keysize 2048 -validity 10000 \
        -dname "CN=USB OTP, OU=Portable, O=GimpyHand, L=Local, ST=Local, C=CA"
fi

SIGNED="$ANDROID_DIR/app/build/outputs/apk/release/app-release-signed.apk"
"$ANDROID_HOME/build-tools/34.0.0/apksigner" sign \
    --ks "$KEYSTORE" \
    --ks-pass pass:usb-otp-local \
    --key-pass pass:usb-otp-local \
    --out "$SIGNED" \
    "$APK_SRC"

cp "$SIGNED" "$APK_DST"
echo ""
echo "Android APK ready at: $APK_DST"
echo "Install on phone: copy APK from USB bin/ folder and open, or adb install $APK_DST"
