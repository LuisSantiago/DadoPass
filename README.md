<p align="center">
  <img src="app-icon.svg" width="120" alt="DadoPass logo">
</p>

<h1 align="center">DadoPass</h1>
<p align="center"><strong>Your passwords stay on your device.</strong><br>
A local-first desktop password manager for Windows, macOS and Linux.</p>

<p align="center">
  <a href="https://github.com/LuisSantiago/DadoPass/releases/tag/v0.3.0-preview"><img alt="Published preview 0.3.0" src="https://img.shields.io/badge/Preview-v0.3.0-087D50?style=flat-square&logo=github&logoColor=white"></a>
  <a href="https://github.com/LuisSantiago/DadoPass/actions/workflows/build.yml"><img alt="Build status" src="https://github.com/LuisSantiago/DadoPass/actions/workflows/build.yml/badge.svg"></a>
</p>

<p align="center">
  <a href="https://www.dadoestudio.com/"><img alt="Dado Estudio website" src="https://img.shields.io/badge/Dado-Estudio-087D50?style=for-the-badge"></a>
  <a href="https://github.com/sponsors/LuisSantiago"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy%20me%20a%20coffee-Sponsor-087D50?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Download

**Current published preview: v0.3.0.** Choose your platform to download the installer directly.

<p>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.3.0-preview/DadoPass_0.3.0_x64_en-US.msi"><img alt="Download Windows x64 MSI" src="https://img.shields.io/badge/Windows-MSI%20x64-087D50?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0id2hpdGUiIGQ9Ik0xIDFoMTB2MTBIMXpNMTMgMWgxMHYxMEgxM3pNMSAxM2gxMHYxMEgxek0xMyAxM2gxMHYxMEgxM3oiLz48L3N2Zz4%3D&logoColor=white"></a>
</p>
<p>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.3.0-preview/DadoPass_0.3.0_aarch64.dmg"><img alt="Download macOS Apple Silicon DMG" src="https://img.shields.io/badge/macOS-Apple%20Silicon%20DMG-087D50?style=for-the-badge&logo=apple&logoColor=white"></a>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.3.0-preview/DadoPass_0.3.0_x64.dmg"><img alt="Download macOS Intel DMG" src="https://img.shields.io/badge/macOS-Intel%20DMG-4E4E4D?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.3.0-preview/DadoPass_0.3.0_amd64.AppImage"><img alt="Download Linux x64 AppImage" src="https://img.shields.io/badge/Linux-AppImage%20x64-087D50?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.3.0-preview/DadoPass_0.3.0_amd64.deb"><img alt="Download Linux x64 DEB" src="https://img.shields.io/badge/Linux-DEB%20x64-4E4E4D?style=for-the-badge&logo=linux&logoColor=white"></a>
</p>

[Verify SHA-256 checksums](https://github.com/LuisSantiago/DadoPass/releases/download/v0.3.0-preview/SHA256SUMS.txt) · [Other versions and release notes](https://github.com/LuisSantiago/DadoPass/releases)

**Unsigned development preview.** DadoPass has not been independently audited. Test only with fictitious credentials, including imports and backup restores. Keep OS protections enabled.

## A local vault for passwords and more

Keep logins, secure notes, cards, identities and API keys in separate folders or vaults. DadoPass does not require a cloud account. The 0.4.0 source introduces an optional local Chromium companion; the published 0.3.0 installers do not include this integration.

## Features

| Vault | Everyday use | Import and recovery |
| --- | --- | --- |
| Independent local vaults, favorites, folders and Trash | Tray lock, session-only PIN, auto-lock and clipboard expiry | Encrypted backup export/import and rotating encrypted snapshots |
| Custom fields, password history and encrypted attachments | Password, PIN and passphrase generator; TOTP | KeePass KDBX, supported CSV and Bitwarden JSON import |
| Search, sort, filter and bulk actions | Local checks for duplicates, missing TOTP and insecure URLs | Restore deleted items or previous passwords |

**Interface:** English, Spanish, French, German, Italian and Portuguese, with light, dark and system themes.

## Getting started

1. Create a vault with a master password and add a fictitious entry.
2. Lock and reopen it. Use **Ctrl + Alt + P** on Windows/Linux or **Cmd + Alt + P** on macOS for quick search where global shortcuts are supported.
3. Export an encrypted backup and test restoring it before relying on backup or import behavior. Keep the original export until migration has been verified.


## Local browser and suite integration

The 0.4.0 source adds an opt-in [Chromium companion](browser-extension/README.md). Install the unpacked extension, pair it in desktop Settings, visit a matching HTTPS login page, and select the entry to fill. The bridge listens on a random loopback port, requires an ephemeral pairing secret tied to the extension ID, and is revoked when the vault locks. No vault upload, browser-wide content scripts, or automatic form submission.

For **DadoDatabase**, create a Database entry with a compatible SQL connection URL (or Engine, Host, Port and Database fields), username and password. Click **Copy for DadoDatabase** and paste the URL into that application's existing Import connection URL field. This copies a credential-bearing URL to the expiring clipboard; it does not transmit credentials in URLs or command-line arguments between processes.

**Encrypted folder exchange:** choose a dedicated local or LAN-shared folder for a single vault, authenticate with its current master password, and synchronise explicitly. Use the same master password on both devices. The shared file is encrypted; divergent versions are retained as separate entries, and permanent deletions are not automatically propagated. It is not a continuous background sync or remote service. Keep independent encrypted backups.

## Changelog

### 0.4.1 — Source preview; installers pending verification

- Optional session-only Windows Hello / macOS Touch ID unlock, enrolled using the current vault master password and a native OS verification prompt. No biometric data, master password or key is written to disk by this feature. The app deliberately keeps the vault key in zeroizing process memory while enabled, even when locked, for up to eight hours. It is cleared on exit, disable, profile/password change or detected suspension. Restarting still requires the master password. Linux does not offer OS unlock. Windows Hello may use the OS PIN. Actual hardware verification requires desktop testing.
- Additional native tests for synthetic QR decoding and biometric lease validity.

### 0.4.0 — Local browser companion and folder exchange

- Local Chromium companion with site-specific, user-initiated password filling and temporary pairing.
- Offline import of TOTP secrets from PNG/JPEG QR images (one supported 6-digit, 30-second SHA-1 TOTP URI per image).
- Encrypted manual folder exchange with conflict preservation, and an expiring SQL connection URL for DadoDatabase.
- Lock when a substantial scheduler/clock gap suggests suspend or hibernation; the regular inactivity lock remains enabled.
- Passkey reference records (provider/account/credential ID only, not a WebAuthn authenticator).
- Windows no-install ZIP and Chromium ZIP are intended release artifacts when CI succeeds.


### 0.3.0 — Multiple vaults and local recovery

- Shared localized Dado Suite welcome and update check, optional startup display, version status, and explicit download or skip.
- Multiple independent local vaults, each with its own master password. Vault names are non-secret local preferences; the existing vault remains the default.
- Daily rotating encrypted snapshots (up to seven per vault), configurable in Settings. Snapshots can preserve old passwords and deleted entries; a snapshot made before a master-password change requires the old password.
- Local encrypted attachments (5 MiB each, 20 per entry within the existing overall vault size limit); export only to an explicitly chosen file, which is plaintext.
- Exact duplicate detection and reversible cleanup via Trash, missing-TOTP and insecure-URL audit indicators, expiration dates, password history restore, nested folder paths, additional credential templates and configurable locking on focus loss.
- Quick local search from the global Ctrl/Command+Alt+P shortcut where supported by the desktop environment.
- Random 6–12-word passphrases using the [EFF large wordlist](https://www.eff.org/files/2016/07/18/eff_large_wordlist.txt) (Electronic Frontier Foundation, 2016).
- Password-protected KeePass KDBX import using the Rust keepass library, including standard entries, groups, custom fields and tags. KeePass keyfiles, attachments and prior revisions are not migrated. Browser and 1Password CSV imports accept recognized login columns; 1PUX is not supported. Always keep original exports until migration is verified.

Actual WebAuthn website passkey creation/signing is not implemented. Passkey references are only an inventory. Optional process-session OS verification does not make DadoPass a website passkey provider. No biometric data is collected.

## Security
The optional quick unlock PIN accepts four or more characters (letters, digits and symbols) after master-password authentication. It wraps the vault key in process memory only, is discarded when DadoPass exits or the master password changes, and is disabled after five unsuccessful attempts. The master password remains at least 12 characters and is required after a restart. Closing the window locks and hides the vault when the platform tray is available; quitting exits the process.

Argon2id (64 MiB, 3 iterations) and XChaCha20-Poly1305 authenticated encryption, random nonces, atomic file replacement, backend auto-lock after five minutes and clipboard clearing after 30 seconds or on normal lock/exit if unchanged. Password history is encrypted with the vault. CSV and Bitwarden unencrypted JSON imports are plaintext; remove those files securely when no longer needed. Exports use the vault master password. This is an unsigned development preview, not independently audited. Do not use for important secrets until reviewed and tested. No protection against compromised operating systems, keyloggers or memory inspection. Clipboard managers may retain copies.

## Build from source

Install Node.js 22, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri -- icon app-icon.svg
npm run tauri -- dev
```

Run `npm run build`, `node --experimental-strip-types --test tests/*.test.mts` and `cargo test --manifest-path src-tauri/Cargo.toml` for checks. Build installers with `npm run tauri -- build`. CI publishes unsigned preview installers when all four platform jobs succeed.

## Updates and privacy
Non-profit, local-first software developed by [Dado Estudio](https://www.dadoestudio.com/) · Luis Santiago. The update checker reads the public Dado release catalogue (application ID 3 only) without sending vault contents, device IDs or analytics. The connection itself may be logged by the service provider. Downloads open official GitHub release assets on explicit request; unsigned preview builds are not automatically installed.

## Dado Suite

[DadoDatabase](https://github.com/LuisSantiago/DadoDatabase) · [DadoNotes](https://github.com/LuisSantiago/DadoNotes)

## Feedback and support

[Report an issue](https://github.com/LuisSantiago/DadoPass/issues) · [Dado Estudio](https://www.dadoestudio.com/)

Do not include real credentials, vault files, backup files or unredacted imports in a report.

