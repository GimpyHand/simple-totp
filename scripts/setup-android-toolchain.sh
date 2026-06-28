#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TOOLCHAIN="$ROOT/.toolchain"
mkdir -p "$TOOLCHAIN"

export JAVA_HOME="$TOOLCHAIN/jdk-17"
export ANDROID_HOME="$TOOLCHAIN/android-sdk"

if [[ ! -x "$JAVA_HOME/bin/java" ]]; then
    echo "Downloading JDK 17..."
    wget -q "https://github.com/adoptium/temurin17-binaries/releases/download/jdk-17.0.13%2B11/OpenJDK17U-jdk_x64_linux_hotspot_17.0.13_11.tar.gz" \
        -O "$TOOLCHAIN/jdk17.tar.gz"
    tar xzf "$TOOLCHAIN/jdk17.tar.gz" -C "$TOOLCHAIN"
    mv "$TOOLCHAIN/jdk-"* "$JAVA_HOME" 2>/dev/null || mv "$TOOLCHAIN/jdk-17.0.13+11" "$JAVA_HOME"
    rm -f "$TOOLCHAIN/jdk17.tar.gz"
fi

if [[ ! -d "$ANDROID_HOME/cmdline-tools/latest" ]]; then
    echo "Downloading Android command-line tools..."
    mkdir -p "$ANDROID_HOME/cmdline-tools"
    wget -q "https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip" \
        -O "$TOOLCHAIN/cmdline-tools.zip"
    unzip -q "$TOOLCHAIN/cmdline-tools.zip" -d /tmp/clt-$$
    mv /tmp/clt-$$/cmdline-tools "$ANDROID_HOME/cmdline-tools/latest"
    rm -rf /tmp/clt-$$ "$TOOLCHAIN/cmdline-tools.zip"
fi

echo "Installing Android SDK packages..."
yes | "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$ANDROID_HOME" \
    "platform-tools" "platforms;android-34" "build-tools;34.0.0" >/dev/null

cd "$ROOT/android"
if [[ ! -f gradlew ]]; then
    "$TOOLCHAIN/gradle-8.7/bin/gradle" wrapper --gradle-version 8.7 2>/dev/null || {
        wget -q "https://services.gradle.org/distributions/gradle-8.7-bin.zip" -O "$TOOLCHAIN/gradle.zip"
        unzip -q "$TOOLCHAIN/gradle.zip" -d "$TOOLCHAIN"
        rm "$TOOLCHAIN/gradle.zip"
        "$TOOLCHAIN/gradle-8.7/bin/gradle" wrapper --gradle-version 8.7
    }
fi

chmod +x "$ROOT/scripts/build-android.sh"
echo "Android toolchain ready."
echo "Build APK: ./scripts/build-android.sh"
