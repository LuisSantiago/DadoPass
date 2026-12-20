# Native DadoPass preview

The native crate is `native/Cargo.toml`, with Slint/Winit and the software renderer. No Tauri or embedded browser is used by this executable. The existing Tauri sources are retained for fallback, and the old workflow is manual only.

## Safety and compatibility

Use fictitious entries until this preview has been reviewed and tested on the target operating system. Back up your encrypted data from your existing version and close the old application before testing. Both versions use the same local application data directory (`com.dado.pass`), vault file format and exclusive vault lock. MSIX installations may have their own redirected application-data directory; do not assume that a Store install automatically finds a portable vault. Use an encrypted export/import to move data between installations. Settings specific to Slint live in `native-settings.json`. Windows Hello/Touch ID are not implemented in the native preview. English and Spanish are available; other legacy translations and system theme integration are pending.

## Build

Rust 1.95 or later and the platform build toolchain are required. On Debian/Ubuntu install `pkg-config libfontconfig1-dev libxkbcommon-dev libx11-dev libxcb1-dev libwayland-dev libdbus-1-dev`. Windows requires the MSVC Rust target and Windows SDK for MSIX. macOS requires Xcode command line tools. On Linux a desktop session with an X11/Wayland display is required, and XDG desktop portals may be required for file dialogs. The global shortcut and tray depend on desktop support.

Run `cargo test --locked --manifest-path native/Cargo.toml`, then `cargo build --release --locked --manifest-path native/Cargo.toml`. CI builds test artifacts, not automatic public releases. See the Windows Store instructions for identity configuration.

## Measure memory

Use the same machine, OS, release build, vault and window size. Measure both the process and every child process (including WebView2 processes for legacy Tauri) with Task Manager or Process Explorer. Record private working set and private bytes after 60 seconds at the locked screen, unlocked idle, after searching a large vault and during unlock. Repeat each run three times. Do not compare a debug build against a release build. Argon2id intentionally needs approximately 64 MiB while deriving the key; reducing its cost would weaken password protection. No measured memory result is claimed until these tests have been run.

## Common welcome, updates and support

Ctrl+F (Command+F on macOS) focuses the application search. The welcome screen shares donation and update buttons, the same core principles and a product-specific tip.

The identical files `native/ui/theme.slint`, `native/ui/suite.slint` and `native/src/suite_native.rs` are maintained together across DadoPass, DadoNotes and DadoDatabase. Theme tokens select green, blue or coral without changing layout and control behavior.

The native client retrieves `https://dadoapi.in.com.es//api/records/v1/application_releases?limit=20`. Its complete lookup has a five-second deadline, bounded pagination and a platform-specific SemVer comparison. Only published records for the correct application ID and compatible native assets from the corresponding official GitHub release repository are accepted. For native releases use filenames containing `_native_` and the existing per-platform URL fields (Windows ZIP, Linux DEB, macOS DMG). The Store manages MSIX updates. The download button opens the verified repository URL in the system browser; the app does not download and execute installers automatically or send workspace information.

Build:
```sh
cargo test --locked --manifest-path native/Cargo.toml
cargo run --locked --manifest-path native/Cargo.toml
```

The Windows MSIX uses configurable Partner Center variables; without identity values it is only a test package and is not Store-ready. Existing public releases are not replaced by preview artifacts.
