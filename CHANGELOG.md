# Changelog

## [0.6.0] Release candidate

- Separate actions, folders and tags, entries and details. Compact windows share the organizer and list area.
- Updated welcome, unlock and support screens. Browser pairing now has a dedicated guided panel.
- Companion 0.3.0 supports opt-in HTTPS login and registration prompts. New entries refresh automatically in the native vault.
- Chromium tests use synthetic credentials and a disposable local bridge.

## [0.5.3] Native development preview

- Consistent welcome and support screen with donation, update check and product-specific tip.
- Ctrl+F / Cmd+F focuses search; rounded scroll rails and improved navigation.
- Folder cards now show item counts and the selected folder more clearly.

## [0.5.2] Native development preview

- Unified native Dado visual language, welcome, update catalogue and support.
- Existing native vault, security functions and format remain unchanged. Shared welcome, updates and feedback added.
- Windows x64 ZIP and configurable unsigned MSIX, Linux x64 DEB and tar.gz, macOS Intel and Apple Silicon DMG.
- No embedded browser in the native build; legacy workflow remains separate.

## [0.5.1] - Native interface refinement

- Restore DadoPass’s original light/dark palette and three-pane desktop layout.
- Add rounded native controls, Lucide icons, accessible actions and keyboard focus; refine vault login, list rows, entry reading/editing, settings, About and support.
- Retain the Slint software renderer and encrypted-vault backend; no browser engine or new runtime dependencies.
- Add a headless software-rendering smoke test using only fictional data.


## [0.5.0] - Native Slint development preview

- Replace the embedded webview with a Rust/Slint software-rendered desktop UI on the default build.
- Share the existing encrypted file format, KDF, backups and local browser bridge; preserve the legacy Tauri workflow for comparison.
- Add native About and feedback screens, a paginated vault and separate native preferences.
- Build Windows portable ZIP and configurable MSIX, Linux DEB and tar.gz, and Intel/Apple Silicon macOS DMG.
- Native preview does not yet include OS biometric unlock or all legacy translations. Real-world memory and platform UI testing are pending.


## [0.4.3] - 2026-12-19

- Unify the About window and voluntary bug, suggestion and contact forms; align each request with the TrailBase record schema.
- Build unsigned Windows MSIX packages with configurable Partner Center identity alongside existing installers.
- Memoize filtered vault lists and render at most 150 entries per page.
- Correct the update-service URL and delegate updates to Microsoft Store for packaged installations.


User-facing changes are grouped by version, newest first. Downloadable builds are listed under [GitHub Releases](https://github.com/LuisSantiago/DadoPass/releases).

## [0.4.2] - Suite startup and vault usability

- Match the Dado Suite welcome panel while retaining DadoPass's green accent. Startup update checks are bounded to two seconds while the panel is visible; manual checks retain a longer deadline.
- Dismissing the startup panel during a check no longer opens a second dialog when an update result arrives.
- Improve vault selection and prevent stale entry reloads from repopulating a locked vault.
- The Chromium companion can save a login with explicit confirmation into the active local vault without overwriting existing entries. Filling and saving check the exact HTTPS origin and document; neither submits a form or captures credentials in the background. Saving requires extension 0.2.0 and desktop 0.4.2.

## [0.4.1] - Optional session-only platform unlock

- Optional session-only Windows Hello / macOS Touch ID unlock, enrolled using the current vault master password and a native OS verification prompt. No biometric data, master password or key is written to disk by this feature. The app deliberately keeps the vault key in zeroizing process memory while enabled, even when locked, for up to eight hours. It is cleared on exit, disable, profile/password change or detected suspension. Restarting still requires the master password. Linux does not offer OS unlock. Windows Hello may use the OS PIN. Actual hardware verification requires desktop testing.
- Additional native tests for synthetic QR decoding and biometric lease validity.

## [0.4.0] - Local browser companion and folder exchange

- Local Chromium companion with site-specific, user-initiated password filling and temporary pairing.
- Offline import of TOTP secrets from PNG/JPEG QR images (one supported 6-digit, 30-second SHA-1 TOTP URI per image).
- Encrypted manual folder exchange with conflict preservation, and an expiring SQL connection URL for DadoDatabase.
- Lock when a substantial scheduler/clock gap suggests suspend or hibernation; the regular inactivity lock remains enabled.
- Passkey reference records (provider/account/credential ID only, not a WebAuthn authenticator).
- Added a Windows no-install ZIP and a Chromium extension ZIP to the preview release.


## [0.3.0] - Multiple vaults and local recovery

- Shared localized Dado Suite welcome and update check, optional startup display, version status, and explicit download or skip.
- Multiple independent local vaults, each with its own master password. Vault names are non-secret local preferences; the existing vault remains the default.
- Daily rotating encrypted snapshots (up to seven per vault), configurable in Settings. Snapshots can preserve old passwords and deleted entries; a snapshot made before a master-password change requires the old password.
- Local encrypted attachments (5 MiB each, 20 per entry within the existing overall vault size limit); export only to an explicitly chosen file, which is plaintext.
- Exact duplicate detection and reversible cleanup via Trash, missing-TOTP and insecure-URL audit indicators, expiration dates, password history restore, nested folder paths, additional credential templates and configurable locking on focus loss.
- Quick local search from the global Ctrl/Command+Alt+P shortcut where supported by the desktop environment.
- Random 6–12-word passphrases using the [EFF large wordlist](https://www.eff.org/files/2016/07/18/eff_large_wordlist.txt) (Electronic Frontier Foundation, 2016).
- Password-protected KeePass KDBX import using the Rust keepass library, including standard entries, groups, custom fields and tags. KeePass keyfiles, attachments and prior revisions are not migrated. Browser and 1Password CSV imports accept recognized login columns; 1PUX is not supported. Always keep original exports until migration is verified.

## [0.2.0] - Desktop vault workflows

- Added tray locking, a session-only quick unlock PIN, import tools, vault management and app-specific update checks.

## [0.1.0] - First desktop preview

- Added the local encrypted vault, multilingual desktop interface and Windows, macOS and Linux packages.
