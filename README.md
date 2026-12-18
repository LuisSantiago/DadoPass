# DadoPass 0.3.0 preview
Local-first desktop password manager for Windows, macOS and Linux. Green-themed interface, light/dark/system themes, English, Spanish, French, German, Italian and Portuguese.

## Download
[Preview releases](https://github.com/LuisSantiago/DadoPass/releases) · [Build status](https://github.com/LuisSantiago/DadoPass/actions)

## Features
Encrypted local vault, master password, favorites, folders, trash, search, login/secure note/card/identity/API key categories, custom fields, password history, password generator, TOTP, local security audit, encrypted backup export/import and CSV import. System tray with lock on close, explicit quit, single-instance reopening, session-only PIN unlock, configurable auto-lock and clipboard expiry, item sorting and type filters, bulk move/favorite/duplicate/trash/restore, folder management, automatic TOTP refresh, numeric PIN generator and Bitwarden JSON import. No cloud, telemetry or browser extension.

## New in 0.3.0

- Shared localized Dado Suite welcome and update check, optional startup display, version status, and explicit download or skip.
- Multiple independent local vaults, each with its own master password. Vault names are non-secret local preferences; the existing vault remains the default.
- Daily rotating encrypted snapshots (up to seven per vault), configurable in Settings. Snapshots can preserve old passwords and deleted entries; a snapshot made before a master-password change requires the old password.
- Local encrypted attachments (5 MiB each, 20 per entry within the existing overall vault size limit); export only to an explicitly chosen file, which is plaintext.
- Exact duplicate detection and reversible cleanup via Trash, missing-TOTP and insecure-URL audit indicators, expiration dates, password history restore, nested folder paths, additional credential templates and configurable locking on focus loss.
- Quick local search from the global Ctrl/Command+Alt+P shortcut where supported by the desktop environment.
- Random 6–12-word passphrases using the [EFF large wordlist](https://www.eff.org/files/2016/07/18/eff_large_wordlist.txt) (Electronic Frontier Foundation, 2016).
- Password-protected KeePass KDBX import using the Rust keepass library, including standard entries, groups, custom fields and tags. KeePass keyfiles, attachments and prior revisions are not migrated. Browser and 1Password CSV imports accept recognized login columns; 1PUX is not supported. Always keep original exports until migration is verified.

Browser autofill, passkey storage, biometric unlock, local device-to-device synchronization and direct suite credential sharing are not part of this preview. These require purpose-built, independently reviewed security integrations.

## Security
The optional quick unlock PIN accepts four or more characters (letters, digits and symbols) after master-password authentication. It wraps the vault key in process memory only, is discarded when DadoPass exits or the master password changes, and is disabled after five unsuccessful attempts. The master password remains at least 12 characters and is required after a restart. Closing the window locks and hides the vault when the platform tray is available; quitting exits the process.

Argon2id (64 MiB, 3 iterations) and XChaCha20-Poly1305 authenticated encryption, random nonces, atomic file replacement, backend auto-lock after five minutes and clipboard clearing after 30 seconds or on normal lock/exit if unchanged. Password history is encrypted with the vault. CSV and Bitwarden unencrypted JSON imports are plaintext; remove those files securely when no longer needed. Exports use the vault master password. This is an unsigned development preview, not independently audited. Do not use for important secrets until reviewed and tested. No protection against compromised operating systems, keyloggers or memory inspection. Clipboard managers may retain copies.

## Build
Install Tauri prerequisites, Node 22 and Rust stable. Run npm install, npm run tauri -- icon app-icon.svg, npm run build, node --test tests/*.test.mts, cargo test --manifest-path src-tauri/Cargo.toml, npm run tauri -- build. CI publishes unsigned preview installers after all four platform jobs succeed.

## Updates and privacy
Non-profit, local-first software developed by [Dado Estudio](https://www.dadoestudio.com/) · Luis Santiago. The update checker reads the public Dado release catalogue (application ID 3 only) without sending vault contents, device IDs or analytics. The connection itself may be logged by the service provider. Downloads open official GitHub release assets on explicit request; unsigned preview builds are not automatically installed.
