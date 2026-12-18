# DadoPass
Local-first desktop password manager for Windows, macOS and Linux. Green-themed interface, light/dark/system themes, English, Spanish, French, German, Italian and Portuguese.

## Download
[Preview releases](https://github.com/LuisSantiago/DadoPass/releases) · [Build status](https://github.com/LuisSantiago/DadoPass/actions)

## Features
Encrypted local vault, master password, favorites, folders, trash, search, login/secure note/card/identity/API key categories, custom fields, password history, password generator, TOTP, local security audit, encrypted backup export/import and CSV import. No cloud, telemetry or browser extension.

## Security
Argon2id (64 MiB, 3 iterations) and XChaCha20-Poly1305 authenticated encryption, random nonces, atomic file replacement, backend auto-lock after five minutes and clipboard clearing after 30 seconds or on normal lock/exit if unchanged. Password history is encrypted with the vault. CSV files are plaintext. Exports use the vault master password. This is an unsigned development preview, not independently audited. Do not use for important secrets until reviewed and tested. No protection against compromised operating systems, keyloggers or memory inspection. Clipboard managers may retain copies.

## Build
Install Tauri prerequisites, Node 22 and Rust stable. Run npm install, npm run tauri -- icon app-icon.svg, npm run build, cargo test --manifest-path src-tauri/Cargo.toml, npm run tauri -- build. CI publishes unsigned preview installers after all four platform jobs succeed.

## Updates and privacy
Non-profit, local-first software developed by [Dado Estudio](https://www.dadoestudio.com/) · Luis Santiago. The update checker reads the public Dado release catalogue without sending vault contents, device IDs or analytics. The connection itself may be logged by the service provider. Downloads open official GitHub release assets on explicit request; unsigned preview builds are not automatically installed.
