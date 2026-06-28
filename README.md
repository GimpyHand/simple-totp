# simple-totp

Portable, offline TOTP authenticator that runs from a USB drive. Encrypted vault, CLI + GUI, Bitwarden import.

**Repository:** https://github.com/GimpyHand/simple-totp

## Features

- Encrypted vault (Argon2id + ChaCha20-Poly1305) stored at `vault/vault.enc`
- GUI for search, copy, and countdown timers
- CLI for scripting and headless use
- Import from Bitwarden Authenticator JSON exports
- No installation required on the USB stick — copy the folder and run

## Requirements

| Platform | Build from source | Run from USB |
|----------|-------------------|--------------|
| Linux | Rust, C compiler, X11/Wayland dev libs | Any x86_64 Linux with OpenGL |
| Windows | Rust, MSVC build tools (to compile) | Windows 10+ (double-click `run-windows.bat`) |
| Android | JDK 17 + Android SDK (see below) | Android 8+ — install `bin/usb-otp-android.apk` |

## 1. Clone and set up

```bash
git clone https://github.com/GimpyHand/simple-totp.git
cd simple-totp
./scripts/setup.sh
```

`setup.sh` makes scripts executable, configures a C compiler (gcc or Zig), and runs tests.

### Linux build dependencies

**Debian / Ubuntu:**

```bash
sudo apt install build-essential pkg-config curl \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libssl-dev
```

**Fedora:**

```bash
sudo dnf install gcc pkg-config libxcb-devel libxkbcommon-devel openssl-devel
```

**Arch:**

```bash
sudo pacman -S base-devel pkg-config libxcb libxkbcommon openssl
```

If you cannot install a system compiler, the setup script can download Zig instead:

```bash
./scripts/setup-toolchain.sh
```

### Install Rust

If `cargo` is not found: https://rustup.rs

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

## 2. Develop and run locally

```bash
# Fast debug build (~30s first time, then instant)
./scripts/build-dev.sh
./target/debug/otp

# Release build (~1 min)
cargo build --release
./target/release/otp
```

`build-dev.sh` updates `target/debug/otp`. **`build-usb.sh` does not** — it only builds `usb-otp/usb-otp` (release-small, cross-target). After a USB build, run `./usb-otp/usb-otp`, not `target/debug/otp`.

Run without arguments to open the GUI. Pass subcommands for CLI use (`init`, `list`, `code`, `copy`, `import`, `change-password`).

```bash
cargo test
```

## 3. Build the USB package

```bash
./scripts/build-usb.sh
./usb-otp/usb-otp
```

Output folder: `usb-otp/`

```
usb-otp/
├── usb-otp           # Linux binary — double-click to launch
├── run-linux.sh      # optional terminal launcher
├── run-windows.bat   # Windows launcher
├── bin/              # Windows binary + Android APK
│   ├── otp-windows.exe
│   └── usb-otp-android.apk
├── vault/            # encrypted data (created on first use)
└── README.txt        # end-user instructions
```

The USB build uses the `release-small` profile (full LTO, ~2–3 minutes). The link step is quiet — that is normal.

### Cross-compile Windows binary (optional, Linux host)

```bash
sudo apt install mingw-w64
./scripts/build-usb.sh
```

Or build natively on Windows:

```bat
cargo build --profile release-small
copy target\release-small\otp.exe usb-otp\bin\otp-windows.exe
```

### Build Android APK (optional, Linux host)

```bash
./scripts/setup-android-toolchain.sh   # once — downloads JDK + SDK to .toolchain/
./scripts/build-android.sh             # → usb-otp/bin/usb-otp-android.apk
```

`build-usb.sh` builds the APK automatically when the Android toolchain is present.

**Android use:** Install the APK on your phone. Connect the USB drive via OTG, open the app, choose the `usb-otp` folder, unlock with your master password. Codes are read from `vault/vault.enc` in memory only — unplug the drive or delete the vault and they disappear. Nothing is cached on the phone.

## 4. Copy to a USB drive

```bash
USB_DEST=/media/$USER/MYUSB/otp ./scripts/deploy-usb.sh
# or
./scripts/deploy-usb.sh /media/$USER/MYUSB/otp
```

`deploy-usb.sh` builds (unless `SKIP_BUILD=1`), copies the package, and preserves an existing `vault/vault.enc`.

**Linux launch:** open the folder in your file manager and double-click `usb-otp`. On first run, click **Run** or enable **Allow executing**.

**Windows launch:** double-click `run-windows.bat`.

> **Note:** `.desktop` files on exFAT USB drives do not work reliably on GNOME/Ubuntu. Double-click the `usb-otp` binary directly instead.

See [packaging/README.txt](packaging/README.txt) for end-user documentation shipped on the USB.

## CLI examples

```bash
./target/release/otp init --password '...' --confirm-password '...'
./target/release/otp import bitwarden export.json --password '...'
./target/release/otp list --password '...'
./target/release/otp code "Amazon" --password '...'
./target/release/otp copy "Amazon" --password '...'
./target/release/otp change-password \
  --password 'old' --new-password 'new' --confirm-new-password 'new'
```

Import expects a **Bitwarden Authenticator** export (JSON with `otpauth://` URIs), not a password-vault-only export.

## Project layout

```
src/
  cli/          CLI commands
  gui/          egui interface
  vault/        encryption and entries
  totp/         code generation
  import/       Bitwarden JSON import
android/        Kotlin/Compose Android app (reads vault via USB OTG)
scripts/
  setup.sh      first-time setup after clone
  build-dev.sh  fast debug builds
  build-usb.sh  production USB package
  build-android.sh  Android APK for usb-otp/bin/
  setup-android-toolchain.sh  JDK + SDK bootstrap
  deploy-usb.sh copy package to a USB path
packaging/      files copied into usb-otp/
```

## License

MIT — see [LICENSE](LICENSE).
