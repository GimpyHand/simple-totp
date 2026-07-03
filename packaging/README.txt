USB OTP - Portable Password Manager & TOTP Authenticator
========================================================

Quick start
-----------
Linux:   In your file manager, open this folder and double-click "usb-otp"
         (first time: right-click → Properties → Permissions → Allow executing,
          or click "Run" when prompted)
Windows: double-click run-windows.bat

No installation required. Everything stays on this USB folder.

First-time setup
----------------
1. Launch the app (GUI opens when run without arguments).
2. Create a master password when prompted.
3. Import your Bitwarden export:
   - CLI: ./usb-otp import bitwarden /path/to/export.json --password '...'
   - GUI: Menu ▾ → Import Bitwarden… (after unlocking)
   Full vault exports (passwords + TOTP) and Authenticator-only exports both work.
4. Verify a few codes match Bitwarden mobile before relying on this app.

Daily use
---------
1. Plug in USB drive.
2. Double-click "usb-otp" (Linux) or run-windows.bat (Windows).
3. Enter master password.
4. **Passwords** tab (default): search logins, copy username/password, optional TOTP.
5. **Authenticator** tab: standalone OTP codes with countdown and copy.
6. Click Lock (or close the window) and unplug the drive.

CLI commands
------------
./usb-otp init --password <pw> --confirm-password <pw>
./usb-otp change-password --password <current> --new-password <new> --confirm-new-password <new>
./usb-otp list-logins --password <pw>
./usb-otp add-login "Site" -u user --password <login-pw> --master-password <vault-pw>
./usb-otp get-password "Site" --password <pw>
./usb-otp copy-password "Site" --password <pw>
./usb-otp copy-username "Site" --password <pw>
./usb-otp list --password <pw>
./usb-otp code <account> --password <pw>
./usb-otp copy <account> --password <pw>
./usb-otp import bitwarden <export.json> --password <vault-pw>

Linux note
----------
Do not use .desktop launcher files on exFAT USB drives — GNOME/Ubuntu cannot
run them reliably. Double-click the "usb-otp" program file directly instead.

Security notes
--------------
- Your vault is encrypted at vault/vault.enc (created by the app on first use).
- Update scripts never modify vault/vault.enc.
- Passwords and OTP secrets share one master password.
- Use a strong master password (8+ characters minimum).
- Do not store your master password on the USB drive.
- Clipboard clears ~30 seconds after copy.
- The app is fully offline; no data is written outside this folder.

Requirements
------------
- No installation or admin rights required.
- Windows: SmartScreen may warn on first run; normal for unsigned portable apps.
