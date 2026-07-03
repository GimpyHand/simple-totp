# simple-totp

Portable, offline password manager and TOTP authenticator that runs from a USB drive. One encrypted vault, CLI + GUI, Bitwarden import.

**Repository:** https://github.com/GimpyHand/simple-totp

## Features

- Encrypted vault (Argon2id + ChaCha20-Poly1305) stored at `vault/vault.enc`
- **Passwords** tab: usernames, passwords, URLs, notes, optional embedded TOTP
- **Authenticator** tab: standalone 6-digit OTP codes (same as before)
- GUI for search, copy, reveal, and countdown timers
- CLI for scripting and headless use
- Import from full **Bitwarden vault** or **Authenticator** JSON exports (PBKDF2 and Argon2 encrypted exports)
- No installation required on the USB stick — copy the folder and run

## Requirements

| Platform | Build from source | Run from USB |
|----------|-------------------|--------------|
| Linux | Rust, C compiler, X11/Wayland dev libs | Any x86_64 Linux with OpenGL |
| Windows | Rust, MSVC build tools (to compile) | Windows 10+ (double-click `run-windows.bat`) |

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

Run without arguments to open the GUI. Pass subcommands for CLI use (`init`, `list`, `list-logins`, `add-login`, `code`, `copy`, `get-password`, `import`, `change-password`, etc.).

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
├── bin/              # Windows binary (if cross-compiled)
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
./target/release/otp list-logins --password '...'
./target/release/otp add-login "Example" -u user@example.com --password '...' --master-password '...'
./target/release/otp get-password "Example" --password '...'
./target/release/otp copy-password "Example" --password '...'
./target/release/otp list --password '...'
./target/release/otp code "Amazon" --password '...'
./target/release/otp copy "Amazon" --password '...'
./target/release/otp change-password \
  --password 'old' --new-password 'new' --confirm-new-password 'new'
```

Import accepts a **full Bitwarden vault** export (logins with username/password/URL/TOTP) or an **Authenticator** export (TOTP-only items). Encrypted exports use the Bitwarden export password (PBKDF2 or Argon2id).

## Project layout

```
src/
  cli/          CLI commands
  gui/          egui interface
  vault/        encryption and entries
  totp/         code generation
  import/       Bitwarden JSON import
scripts/
  setup.sh      first-time setup after clone
  build-dev.sh  fast debug builds
  build-usb.sh  production USB package
  deploy-usb.sh copy package to a USB path
packaging/      files copied into usb-otp/
```

## License

MIT — see [LICENSE](LICENSE).
