# simple-totp

Portable USB TOTP authenticator for Linux and Windows. Fully offline, no installation required.

## Build

```bash
cargo build --release
```

USB package:

```bash
./scripts/build-usb.sh
```

## Run

```bash
./target/release/otp              # GUI
./target/release/otp list --password <pw>   # CLI
```

See [packaging/README.txt](packaging/README.txt) for USB usage and migration from Bitwarden.

## Test

```bash
cargo test
```

Change master password (CLI):

```bash
./target/release/otp change-password
```
