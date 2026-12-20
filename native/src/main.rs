#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[path = "../../src-tauri/src/advanced.rs"]
mod advanced;
#[path = "../../src-tauri/src/browser.rs"]
mod browser;
mod core;
#[path = "../../src-tauri/src/feedback.rs"]
mod feedback;
mod host;
#[path = "../../src-tauri/src/integrations.rs"]
mod integrations;
#[path = "../../src-tauri/src/quick_pin.rs"]
mod quick_pin;
#[path = "../../src-tauri/src/suite.rs"]
mod suite;
mod ui;
mod suite_native;
#[path = "../../src-tauri/src/vault.rs"]
mod vault;
use core::{code, schedule_clipboard_clear, write_sensitive_clipboard, Store};
slint::include_modules!();
fn main() {
    if let Err(error) = ui::run() {
        eprintln!("DadoPass: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod ui_preview;
