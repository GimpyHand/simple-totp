USB OTP - Portable TOTP Authenticator
=====================================

Quick start
-----------
Linux:   ./run-linux.sh
Windows: double-click run-windows.bat

First-time setup
----------------
1. Launch the app (GUI opens when run without arguments).
2. Create a master password when prompted.
3. Import your Bitwarden export:
   - CLI: bin/otp-linux import bitwarden /path/to/export.json
   - GUI: click "Import Bitwarden" after unlocking
4. Verify a few codes match Bitwarden mobile before relying on this app.

Daily use
---------
1. Plug in USB drive.
2. Run the launcher for your OS.
3. Enter master password.
4. Search for the account and click Copy.
5. Click Lock (or close the window) and unplug the drive.

CLI commands
------------
bin/otp-linux init --password <pw> --confirm-password <pw>
bin/otp-linux change-password --password <current> --new-password <new> --confirm-new-password <new>
bin/otp-linux list --password <pw>
bin/otp-linux code <account> --password <pw>
bin/otp-linux copy <account> --password <pw>
bin/otp-linux import bitwarden <export.json> --password <pw>

Security notes
--------------
- Your vault is encrypted at vault/vault.enc.
- Use a strong master password (8+ characters minimum).
- Do not store your master password on the USB drive.
- The app is fully offline; no data is written outside this folder.

Requirements
------------
- No installation or admin rights required.
- Linux: run-linux.sh must be executable (chmod +x run-linux.sh).
- Windows: SmartScreen may warn on first run; this is normal for unsigned portable apps.
