<p align="center">
  <img src="app-icon.svg" width="120" alt="DadoPass logo">
</p>

<h1 align="center">DadoPass</h1>
<p align="center"><strong>Your passwords stay on your device.</strong><br>
A local-first desktop password manager for Windows, macOS and Linux.</p>

<p align="center">
  <a href="https://github.com/LuisSantiago/DadoPass/releases/tag/v0.4.2-preview"><img alt="Published preview 0.4.2" src="https://img.shields.io/badge/Preview-v0.4.2-087D50?style=flat-square&logo=github&logoColor=white"></a>
  <a href="https://github.com/LuisSantiago/DadoPass/actions/workflows/build.yml"><img alt="Build status" src="https://github.com/LuisSantiago/DadoPass/actions/workflows/build.yml/badge.svg"></a>
</p>

<p align="center">
  <a href="https://www.dadoestudio.com/"><img alt="Dado Estudio website" src="https://img.shields.io/badge/Dado-Estudio-087D50?style=for-the-badge"></a>
  <a href="https://github.com/sponsors/LuisSantiago"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy%20me%20a%20coffee-Sponsor-087D50?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Native Slint development preview (0.5.3)

The `main` branch now builds DadoPass as a native Rust/Slint desktop app, using the software renderer and no embedded web browser. The native interface uses the original DadoPass palette, familiar vault navigation, rounded native controls and Lucide icons. [Native build artifacts](https://github.com/LuisSantiago/DadoPass/actions/workflows/build.yml) target Windows x64, Linux x64 and macOS Intel/Apple Silicon. These are experimental builds for testing with dummy data. The existing published downloads below remain available.

The encrypted vault format, Argon2id parameters and backup format are unchanged. Close the legacy app and make an encrypted backup before testing the native app. Native settings are stored separately. Windows Hello/Touch ID, the other four translations and some polish from the legacy interface are not yet in the native version. The legacy build remains available via the manual [Tauri workflow](https://github.com/LuisSantiago/DadoPass/actions/workflows/legacy-tauri.yml).

```sh
cargo run --locked --manifest-path native/Cargo.toml
cargo test --locked --manifest-path native/Cargo.toml
```

[Light theme](docs/screenshots/native-0.5.3-light.png) · [Dark theme](docs/screenshots/native-0.5.3-dark.png) · [Welcome](docs/screenshots/native-welcome.png) (native software-rendered previews, fictional data).

See [native preview notes](docs/native.md) for build prerequisites, migration and memory measurement.

[![Made with Slint](docs/slint-attribution.png)](https://slint.dev/)

## Download

**Current published preview: v0.4.2.** Choose your platform to download the installer directly.

<p>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/DadoPass_0.4.2_x64_en-US.msi"><img alt="Download Windows x64 MSI" src="https://img.shields.io/badge/Windows-MSI%20x64-087D50?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0id2hpdGUiIGQ9Ik0xIDFoMTB2MTBIMXpNMTMgMWgxMHYxMEgxM3pNMSAxM2gxMHYxMEgxek0xMyAxM2gxMHYxMEgxM3oiLz48L3N2Zz4%3D&logoColor=white"></a>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/DadoPass_0.4.2_x64_portable.zip"><img alt="Download Windows x64 portable ZIP" src="https://img.shields.io/badge/Windows-Portable%20ZIP-4E4E4D?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0id2hpdGUiIGQ9Ik0xIDFoMTB2MTBIMXpNMTMgMWgxMHYxMEgxM3pNMSAxM2gxMHYxMEgxek0xMyAxM2gxMHYxMEgxM3oiLz48L3N2Zz4%3D&logoColor=white"></a>
</p>
<p>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/DadoPass_0.4.2_aarch64.dmg"><img alt="Download macOS Apple Silicon DMG" src="https://img.shields.io/badge/macOS-Apple%20Silicon%20DMG-087D50?style=for-the-badge&logo=apple&logoColor=white"></a>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/DadoPass_0.4.2_x64.dmg"><img alt="Download macOS Intel DMG" src="https://img.shields.io/badge/macOS-Intel%20DMG-4E4E4D?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/DadoPass_0.4.2_amd64.AppImage"><img alt="Download Linux x64 AppImage" src="https://img.shields.io/badge/Linux-AppImage%20x64-087D50?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/DadoPass_0.4.2_amd64.deb"><img alt="Download Linux x64 DEB" src="https://img.shields.io/badge/Linux-DEB%20x64-4E4E4D?style=for-the-badge&logo=linux&logoColor=white"></a>
</p>

[Download the Chromium companion ZIP](https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/DadoPass_0.4.2_Chromium.zip) · [Verify SHA-256 checksums](https://github.com/LuisSantiago/DadoPass/releases/download/v0.4.2-preview/SHA256SUMS.txt) · [Other versions and release notes](https://github.com/LuisSantiago/DadoPass/releases)

**Unsigned development preview.** DadoPass has not been independently audited. Test only with fictitious credentials, including imports and backup restores. Keep OS protections enabled.

## A local vault for passwords and more

Keep logins, secure notes, cards, identities and API keys in separate folders or vaults. DadoPass does not require a cloud account. The published 0.4.1 preview includes an optional local Chromium companion.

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

The 0.4.2 preview supports an opt-in [Chromium companion](browser-extension/README.md). Install the unpacked extension, pair it in desktop Settings, visit a matching HTTPS login page, and select the entry to fill. The bridge listens on a random loopback port, requires an ephemeral pairing secret tied to the extension ID, and is revoked when the vault locks. No vault upload, browser-wide content scripts, or automatic form submission. The 0.4.2 desktop build adds a two-step **Review login on this page** flow in version 0.2.0 of the companion: review the page and username, then confirm **Save to DadoPass**. The app creates an entry in the local vault without overwriting existing credentials. Saving requires DadoPass 0.4.2 or newer and companion version 0.2.0 or newer; earlier desktop versions are fill-only.

For **DadoDatabase**, create a Database entry with a compatible SQL connection URL (or Engine, Host, Port and Database fields), username and password. Click **Copy for DadoDatabase** and paste the URL into that application's existing Import connection URL field. This copies a credential-bearing URL to the expiring clipboard; it does not transmit credentials in URLs or command-line arguments between processes.

**Encrypted folder exchange:** choose a dedicated local or LAN-shared folder for a single vault, authenticate with its current master password, and synchronise explicitly. Use the same master password on both devices. The shared file is encrypted; divergent versions are retained as separate entries, and permanent deletions are not automatically propagated. It is not a continuous background sync or remote service. Keep independent encrypted backups.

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

## Changelog

See [CHANGELOG.md](CHANGELOG.md) for the version-by-version history.


### Windows Microsoft Store package

The Windows GitHub Actions build creates a separate unsigned MSIX artifact. See [Microsoft Store packaging and signing](docs/windows-store.md) for identity configuration, testing and submission.


## License

The application source code is available under the [MIT license](LICENSE). Third-party dependencies retain their respective licenses.
