//! Native clipboard and shared state. No webview or IPC.
use crate::{browser::BrowserBridge, core::Store};
use std::sync::{Arc, Mutex};

pub(crate) mod async_runtime {
    pub use tokio::{spawn, task::spawn_blocking};
}

#[derive(Clone)]
pub(crate) struct AppHandle {
    store: Arc<Store>,
    bridge: Arc<BrowserBridge>,
    clipboard: Arc<Mutex<Option<arboard::Clipboard>>>,
}
pub(crate) trait HostState {
    fn get(host: &AppHandle) -> &Self;
}
impl HostState for Store {
    fn get(host: &AppHandle) -> &Self {
        &host.store
    }
}
impl HostState for BrowserBridge {
    fn get(host: &AppHandle) -> &Self {
        &host.bridge
    }
}

impl AppHandle {
    pub(crate) fn new(store: Store) -> Self {
        Self {
            store: Arc::new(store),
            bridge: Arc::new(BrowserBridge::default()),
            clipboard: Arc::new(Mutex::new(None)),
        }
    }
    pub(crate) fn state<T: HostState>(&self) -> &T {
        T::get(self)
    }
    pub(crate) fn clipboard(&self) -> Clipboard<'_> {
        Clipboard(&self.clipboard)
    }
}
pub(crate) struct Clipboard<'a>(&'a Mutex<Option<arboard::Clipboard>>);
impl Clipboard<'_> {
    fn with<T>(
        &self,
        f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, String> {
        let mut guard = self.0.lock().map_err(|_| "clipboard_failed")?;
        if guard.is_none() {
            *guard = Some(arboard::Clipboard::new().map_err(|_| "clipboard_failed")?);
        }
        f(guard.as_mut().unwrap()).map_err(|_| "clipboard_failed".into())
    }
    pub(crate) fn write_text(&self, value: &str) -> Result<(), String> {
        self.with(|c| c.set_text(value))
    }
    pub(crate) fn read_text(&self) -> Result<String, String> {
        self.with(|c| c.get_text())
    }
    pub(crate) fn clear(&self) -> Result<(), String> {
        self.with(|c| c.clear())
    }
}
