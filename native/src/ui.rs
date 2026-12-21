use crate::{
    browser, core, feedback,
    host::AppHandle,
    integrations, suite,
    vault::{self, Entry, Summary, R},
    AppWindow, DadoTray, DetailRow, FileRow, VaultRow,
};
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use serde::{Deserialize, Serialize};
use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use slint::{CloseRequestResponse, ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant, SystemTime},
};
use zeroize::Zeroizing;

const PAGE: usize = 150;
fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}
fn model<T: 'static + Clone>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}
fn strings(rows: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    model(rows.into_iter().map(ss).collect())
}
fn tr(es: bool, a: &str, b: &str) -> String {
    if es {
        a.into()
    } else {
        b.into()
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    dark: bool,
    es: bool,
    idle: u64,
    clipboard: u64,
    backup: bool,
    blur: bool,
    tray: bool,
    names: HashMap<String, String>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            dark: true,
            es: std::env::var("LANG").unwrap_or_default().starts_with("es"),
            idle: 300,
            clipboard: 30,
            backup: true,
            blur: false,
            tray: false,
            names: HashMap::new(),
        }
    }
}
struct State {
    prefs: Prefs,
    profile_ids: Vec<String>,
    profile: String,
    entries: Vec<Summary>,
    folders: Vec<String>,
    page: usize,
    marked: HashSet<String>,
    draft: Option<Entry>,
    field_index: Option<usize>,
    pending: Option<(String, String)>,
    revealed_at: Option<Instant>,
    auth_result: Option<std::sync::mpsc::Receiver<R<()>>>,
}
impl State {
    fn new(store: &core::Store) -> Self {
        let prefs = std::fs::read(store.root.join("native-settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Prefs>(&b).ok())
            .unwrap_or_default();
        Self {
            prefs,
            profile_ids: vec![],
            profile: "default".into(),
            entries: vec![],
            folders: vec![],
            page: 0,
            marked: HashSet::new(),
            draft: None,
            field_index: None,
            pending: None,
            revealed_at: None,
            auth_result: None,
        }
    }
    fn persist(&self, store: &core::Store) -> R<()> {
        let data = serde_json::to_vec_pretty(&self.prefs).map_err(|_| "write_failed")?;
        vault::atomic(&store.root.join("native-settings.json"), &data, false)
    }
}
fn apply_prefs(ui: &AppWindow, state: &State, store: &core::Store) {
    let p = &state.prefs;
    ui.set_dark(p.dark);
    ui.set_es(p.es);
    ui.set_idle_seconds(p.idle.clamp(60, 3600) as i32);
    ui.set_clipboard_seconds(p.clipboard.clamp(10, 120) as i32);
    ui.set_auto_backup(p.backup);
    ui.set_lock_on_blur(p.blur);
    ui.set_close_to_tray(p.tray && ui.get_tray_available());
    let _ = core::configure_security(store, p.idle.clamp(60, 3600), p.clipboard.clamp(10, 120));
    core::configure_backup(store, p.backup);
}
fn status(ui: &AppWindow, text: impl AsRef<str>) {
    ui.set_status(ss(text));
}
fn msg(ui: &AppWindow, es: &str, en: &str) {
    status(ui, tr(ui.get_es(), es, en))
}
fn error(ui: &AppWindow, e: &str) {
    let s = match e {
        "wrong_password" => tr(
            ui.get_es(),
            "Contraseña incorrecta o archivo dañado.",
            "Incorrect password or damaged vault.",
        ),
        "wrong_pin" => tr(ui.get_es(), "PIN incorrecto.", "Incorrect PIN."),
        "short_password" => tr(
            ui.get_es(),
            "La contraseña debe tener al menos 12 caracteres.",
            "Use at least 12 characters.",
        ),
        "locked" => tr(
            ui.get_es(),
            "La caja fuerte está bloqueada.",
            "The vault is locked.",
        ),
        "another_instance" => tr(
            ui.get_es(),
            "La caja fuerte ya está abierta en otra instancia.",
            "Another instance already owns this vault.",
        ),
        "already_exists" => tr(
            ui.get_es(),
            "Ese archivo ya existe; no se ha sobrescrito.",
            "That file already exists; nothing was overwritten.",
        ),
        "NETWORK" => tr(
            ui.get_es(),
            "No se pudo conectar al servicio.",
            "Unable to connect to the service.",
        ),
        "invalid_email" => tr(
            ui.get_es(),
            "Correo electrónico no válido.",
            "Invalid email.",
        ),
        _ => format!("{}: {}", tr(ui.get_es(), "Error", "Error"), e),
    };
    status(ui, s)
}
fn refresh_profiles(ui: &AppWindow, s: &mut State, store: &core::Store) -> R<()> {
    s.profile_ids = core::vault_profiles(store)?;
    if !s.profile_ids.contains(&s.profile) {
        s.profile_ids.push(s.profile.clone());
    }
    let names = s
        .profile_ids
        .iter()
        .map(|id| {
            if id == "default" {
                tr(ui.get_es(), "Principal", "Default")
            } else {
                s.prefs
                    .names
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| id.chars().take(12).collect())
            }
        })
        .collect::<Vec<_>>();
    ui.set_profiles(strings(names));
    ui.set_profile_index(
        s.profile_ids
            .iter()
            .position(|id| id == &s.profile)
            .unwrap_or(0) as i32,
    );
    ui.set_exists(core::status(store)?.0);
    ui.set_pin_remaining(core::pin_status(store)? as i32);
    Ok(())
}
fn filtered<'a>(ui: &AppWindow, s: &'a State) -> Vec<&'a Summary> {
    let query = ui.get_query().to_lowercase();
    let view = ui.get_view();
    let mut rows = s
        .entries
        .iter()
        .filter(|e| {
            let matches = if view == "trash" {
                e.deleted
            } else if e.deleted {
                false
            } else if view == "favorites" {
                e.favorite
            } else if let Some(tag) = view.strip_prefix("t:") {
                e.tags.split([',',';']).any(|v| v.trim()==tag)
            } else if let Some(folder) = view.strip_prefix("f:") {
                e.folder == folder || e.folder.starts_with(&format!("{folder}/"))
            } else {
                true
            };
            matches
                && (query.is_empty()
                    || [&e.title, &e.username, &e.url, &e.tags, &e.folder, &e.kind]
                        .iter()
                        .any(|v| v.to_lowercase().contains(&query)))
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    rows
}
fn display_rows(ui: &AppWindow, s: &mut State) {
    let (page, total, rows) = {
        let all = filtered(ui, s);
        let total = all.len();
        let page = s.page.min(total.saturating_sub(1) / PAGE);
        let start = page * PAGE;
        let rows = all
            .into_iter()
            .skip(start)
            .take(PAGE)
            .map(|e| VaultRow {
                id: ss(&e.id),
                title: ss(&e.title),
                subtitle: ss(if e.username.is_empty() {
                    if e.url.is_empty() {
                        &e.kind
                    } else {
                        &e.url
                    }
                } else {
                    &e.username
                }),
                kind: ss(&e.kind),
                favorite: e.favorite,
                marked: s.marked.contains(&e.id),
            })
            .collect::<Vec<_>>();
        (page, total, rows)
    };
    s.page = page;
    ui.set_prev_page(page > 0);
    ui.set_next_page((page + 1) * PAGE < total);
    ui.set_page_text(ss(if total == 0 {
        "0".into()
    } else {
        format!(
            "{}–{} / {}",
            page * PAGE + 1,
            ((page + 1) * PAGE).min(total),
            total
        )
    }));
    ui.set_rows(model(rows));
}
fn refresh(ui: &AppWindow, s: &mut State, store: &core::Store) -> R<()> {
    let (entries, folders) = core::list(store)?;
    s.entries = entries;
    s.folders = folders;
    s.folders.sort();
    let tags = s.entries.iter().filter(|e| !e.deleted)
        .flat_map(|e| e.tags.split([',',';'])).map(str::trim).filter(|t| !t.is_empty())
        .map(str::to_owned).collect::<std::collections::BTreeSet<_>>();
    ui.set_tag_options(strings(tags));
    ui.set_folders(strings(s.folders.clone()));
    let mut counts = HashMap::<&str, usize>::new();
    for entry in &s.entries {
        if !entry.deleted {
            *counts.entry(entry.folder.as_str()).or_default() += 1;
        }
    }
    ui.set_folder_counts(strings(s.folders.iter().map(|name| {
        counts
            .get(name.as_str())
            .copied()
            .unwrap_or_default()
            .to_string()
    })));
    display_rows(ui, s);
    Ok(())
}
fn clear_detail(ui: &AppWindow, s: &mut State) {
    s.draft = None;
    s.field_index = None;
    s.revealed_at = None;
    ui.set_selected_id("".into());
    ui.set_selected_deleted(false);
    ui.set_selected_favorite(false);
    ui.set_editing(false);
    ui.set_dirty(false);
    ui.set_item_title("".into());
    ui.set_item_kind("login".into());
    ui.set_item_user("".into());
    ui.set_item_password("".into());
    ui.set_item_url("".into());
    ui.set_item_notes("".into());
    ui.set_item_folder("".into());
    ui.set_item_tags("".into());
    ui.set_item_totp("".into());
    ui.set_item_expiry("".into());
    ui.set_otp("".into());
    ui.set_revealed(false);
    ui.set_field_name("".into());
    ui.set_field_value("".into());
    ui.set_fields(model(Vec::new()));
    ui.set_history(model(Vec::new()));
    ui.set_attachments(model(Vec::new()));
}
fn clear_ui(ui: &AppWindow, s: &mut State, store: &core::Store) {
    clear_detail(ui, s);
    s.entries.clear();
    s.folders.clear();
    s.marked.clear();
    s.pending = None;
    s.page = 0;
    ui.set_unlocked(false);
    ui.set_panel("vault".into());
    ui.set_view("all".into());
    ui.set_query("".into());
    ui.set_rows(model(Vec::new()));
    ui.set_tag_options(model(Vec::new()));
    ui.set_folders(model(Vec::new()));
    ui.set_folder_counts(model(Vec::new()));
    ui.set_audit_rows(model(Vec::new()));
    ui.set_audit_text("".into());
    ui.set_backup_list(model(Vec::new()));
    ui.set_multi(false);
    ui.set_confirm_open(false);
    ui.set_auth_password("".into());
    ui.set_auth_confirm("".into());
    ui.set_current_password("".into());
    ui.set_next_password("".into());
    ui.set_pin("".into());
    ui.set_integration_password("".into());
    ui.set_extension_id("".into());
    ui.set_browser_active(false);
    ui.set_feedback_email("".into());
    ui.set_feedback_title("".into());
    ui.set_feedback_message("".into());
    ui.set_pin_mode(false);
    ui.set_status("".into());
    let _ = refresh_profiles(ui, s, store);
}
fn fields_model(ui: &AppWindow, e: &Entry) {
    ui.set_fields(model(
        e.fields
            .iter()
            .map(|(name, _)| DetailRow {
                name: ss(name),
                value: "".into(),
            })
            .collect(),
    ));
}
fn show_entry(ui: &AppWindow, s: &mut State, e: Entry, editing: bool, store: &core::Store) {
    clear_detail(ui, s);
    ui.set_selected_id(ss(&e.id));
    ui.set_selected_deleted(e.deleted);
    ui.set_selected_favorite(e.favorite);
    ui.set_item_title(ss(&e.title));
    ui.set_item_kind(ss(if e.kind.is_empty() { "login" } else { &e.kind }));
    ui.set_item_user(ss(&e.username));
    ui.set_item_url(ss(&e.url));
    ui.set_item_notes(ss(&e.notes));
    ui.set_item_folder(ss(&e.folder));
    ui.set_item_tags(ss(&e.tags));
    ui.set_item_expiry(ss(&e.expiry));
    ui.set_editing(editing);
    if editing {
        ui.set_item_password(ss(&e.password));
        ui.set_item_totp(ss(&e.totp));
    } else if !e.totp.is_empty() && !e.deleted {
        ui.set_otp(ss(core::totp(store, e.id.clone()).unwrap_or_default()));
    }
    fields_model(ui, &e);
    ui.set_attachments(model(
        e.attachments
            .iter()
            .map(|a| FileRow {
                id: ss(&a.id),
                name: ss(&a.name),
            })
            .collect(),
    ));
    ui.set_history(strings((1..=e.history.len()).map(|i| {
        format!(
            "{} {i}",
            tr(ui.get_es(), "Contraseña anterior", "Previous password")
        )
    })));
    if editing {
        s.draft = Some(e);
    }
}
fn refresh_selected(ui: &AppWindow, s: &mut State, store: &core::Store) -> R<()> {
    let id = ui.get_selected_id().to_string();
    if id.is_empty() {
        return Ok(());
    }
    let e = core::get_entry(store, id)?;
    show_entry(ui, s, e, false, store);
    Ok(())
}
fn confirmed(ui: &AppWindow, s: &mut State, cmd: &str, arg: &str, text: String) {
    s.pending = Some((cmd.into(), arg.into()));
    ui.set_confirm_text(ss(text));
    ui.set_confirm_open(true);
}
fn preflight(ui: &AppWindow, s: &mut State, cmd: &str, arg: &str, force: bool) -> bool {
    if force {
        return true;
    }
    if ui.get_editing()
        && ui.get_dirty()
        && matches!(
            cmd,
            "view"
                | "select"
                | "new"
                | "panel"
                | "audit"
                | "audit-open"
                | "cancel"
                | "search"
                | "close-request"
                | "exit"
        )
    {
        confirmed(
            ui,
            s,
            cmd,
            arg,
            tr(
                ui.get_es(),
                "Hay cambios sin guardar. ¿Descartarlos?",
                "There are unsaved changes. Discard them?",
            ),
        );
        return false;
    }
    if (cmd == "item-action" || cmd == "bulk") && arg == "purge"
        || matches!(
            cmd,
            "folder-delete" | "backups-clear" | "attachment-remove" | "attachment-export"
        )
    {
        let prompt = if cmd == "attachment-export" {
            tr(
                ui.get_es(),
                "El archivo exportado no estará cifrado. ¿Continuar?",
                "The exported file will not be encrypted. Continue?",
            )
        } else {
            tr(
                ui.get_es(),
                "Esta operación no se puede deshacer. ¿Continuar?",
                "This operation cannot be undone. Continue?",
            )
        };
        confirmed(ui, s, cmd, arg, prompt);
        return false;
    }
    true
}
fn dispatch(
    ui: &AppWindow,
    state: &Rc<RefCell<State>>,
    host: &AppHandle,
    rt: &Arc<tokio::runtime::Runtime>,
    cmd: &str,
    arg: &str,
    force: bool,
) -> R<()> {
    let store = host.state::<core::Store>();
    if cmd == "confirm-no" {
        state.borrow_mut().pending = None;
        ui.set_confirm_open(false);
        return Ok(());
    }
    if cmd == "confirm-yes" {
        let p = state.borrow_mut().pending.take();
        ui.set_confirm_open(false);
        if let Some((c, a)) = p {
            return dispatch(ui, state, host, rt, &c, &a, true);
        }
        return Ok(());
    }
    if ui.get_busy() {
        return Ok(());
    }
    if cmd == "lock" {
        core::secure_lock(host, store);
        clear_ui(ui, &mut state.borrow_mut(), store);
        return Ok(());
    }
    if ui.get_unlocked() && !store.is_unlocked() {
        clear_ui(ui, &mut state.borrow_mut(), store);
        return Err("locked".into());
    }
    if !ui.get_unlocked()
        && !matches!(
            cmd,
            "language"
                | "theme"
                | "locked-about"
                | "profile"
                | "new-profile"
                | "toggle-pin"
                | "authenticate"
                | "panel"
                | "website"
                | "releases"
                | "updates"
                | "feedback-send"
                | "exit"
                | "close-request"
        )
    {
        return Err("locked".into());
    }
    if ui.get_unlocked() {
        store.touch();
    }
    let mut s = state.borrow_mut();
    if !preflight(ui, &mut s, cmd, arg, force) {
        return Ok(());
    }
    ui.set_status("".into());
    match cmd {
        "exit" | "close-request" => {
            let hide = cmd == "close-request" && s.prefs.tray && ui.get_tray_available();
            core::secure_lock(host, store);
            clear_ui(ui, &mut s, store);
            if hide {
                let _ = ui.hide();
            } else {
                let _ = slint::quit_event_loop();
            }
        }
        "language" => {
            s.prefs.es = !s.prefs.es;
            ui.set_es(s.prefs.es);
            s.persist(store)?;
            refresh_profiles(ui, &mut s, store)?;
        }
        "theme" => {
            s.prefs.dark = !s.prefs.dark;
            ui.set_dark(s.prefs.dark);
            s.persist(store)?;
        }
        "locked-about" => ui.set_panel("about".into()),
        "profile" => {
            let id = s
                .profile_ids
                .get(ui.get_profile_index().max(0) as usize)
                .ok_or("not_found")?
                .clone();
            core::select_vault(host.clone(), store, id.clone())?;
            s.profile = id;
            ui.set_auth_password("".into());
            ui.set_auth_confirm("".into());
            refresh_profiles(ui, &mut s, store)?;
        }
        "new-profile" => {
            let name = ui.get_new_profile_name().trim().to_string();
            if name.is_empty() {
                return Err("title_required".into());
            }
            let id = vault::id();
            core::select_vault(host.clone(), store, id.clone())?;
            s.prefs.names.insert(id.clone(), name);
            s.profile = id;
            s.persist(store)?;
            ui.set_new_profile_name("".into());
            ui.set_auth_password("".into());
            ui.set_auth_confirm("".into());
            refresh_profiles(ui, &mut s, store)?;
        }
        "toggle-pin" => {
            ui.set_pin_mode(!ui.get_pin_mode());
            ui.set_auth_password("".into());
        }
        "authenticate" => {
            let p = Zeroizing::new(ui.get_auth_password().to_string());
            let confirm = Zeroizing::new(ui.get_auth_confirm().to_string());
            let exists = core::status(store)?.0;
            let pin = ui.get_pin_mode() && exists;
            if !exists && *p != *confirm {
                return Err("password_mismatch".into());
            }
            ui.set_auth_password("".into());
            ui.set_auth_confirm("".into());
            ui.set_busy(true);
            let host = host.clone();
            // The async completion is polled on the UI thread, not through shared Slint properties.
            let (send, recv) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let store = host.state::<core::Store>();
                let result = if pin {
                    core::unlock_pin(store, p.to_string())
                } else if exists {
                    core::unlock(store, p.to_string())
                } else {
                    core::create_vault(store, p.to_string())
                };
                let _ = send.send(result);
            });
            s.auth_result = Some(recv);
        }
        "view" => {
            clear_detail(ui, &mut s);
            ui.set_panel("vault".into());
            ui.set_view(ss(arg));
            ui.set_query("".into());
            s.marked.clear();
            s.page = 0;
            refresh(ui, &mut s, store)?;
        }
        "search" => {
            if ui.get_editing() {
                clear_detail(ui, &mut s);
            }
            ui.set_panel("vault".into());
            ui.set_view("all".into());
            s.page = 0;
            display_rows(ui, &mut s);
        }
        "page" => {
            s.page = if arg == "-1" {
                s.page.saturating_sub(1)
            } else {
                s.page + 1
            };
            display_rows(ui, &mut s);
        }
        "multi" => {
            s.marked.clear();
            display_rows(ui, &mut s);
        }
        "mark-all" => {
            s.marked = filtered(ui, &s).into_iter().map(|e| e.id.clone()).collect();
            display_rows(ui, &mut s);
        }
        "select" | "audit-open" => {
            if ui.get_multi() && cmd == "select" {
                if !s.marked.remove(arg) {
                    s.marked.insert(arg.into());
                }
                display_rows(ui, &mut s);
            } else {
                let e = core::get_entry(store, arg.into())?;
                ui.set_panel("vault".into());
                show_entry(ui, &mut s, e, false, store);
            }
        }
        "new" => {
            let mut e = Entry::default();
            e.kind = "login".into();
            if let Some(f) = ui.get_view().strip_prefix("f:") {
                e.folder = f.into();
            }
            ui.set_panel("vault".into());
            show_entry(ui, &mut s, e, true, store);
        }
        "edit" => {
            let e = core::get_entry(store, ui.get_selected_id().into())?;
            if e.deleted {
                return Err("locked".into());
            }
            show_entry(ui, &mut s, e, true, store);
        }
        "dirty" => {
            if ui.get_editing() {
                ui.set_dirty(true);
                if let Some(e) = s.draft.as_mut() {
                    let kind = ui.get_item_kind().to_string();
                    if e.kind != kind {
                        e.kind = kind.clone();
                        let defaults: &[&str] = match kind.as_str() {
                            "database" => &["Host", "Port", "Database", "Engine"],
                            "ssh" => &["Host", "Port", "Private key", "Public key"],
                            "card" => &["Card number", "Cardholder", "Expiration", "CVV"],
                            "identity" => &["Full name", "Address", "Email"],
                            "api" => &["Endpoint", "Token"],
                            "wifi" => &["SSID", "Security"],
                            "license" => &["Product", "License key", "Vendor"],
                            "recovery" => &["Service", "Recovery codes"],
                            "certificate" => &["Subject", "Issuer", "Private key"],
                            "document" => &["Document number", "Issuer"],
                            "passkey_reference" => &[
                                "Provider",
                                "Account",
                                "Credential ID (public)",
                                "Recovery method",
                            ],
                            _ => &[],
                        };
                        for name in defaults {
                            if !e.fields.iter().any(|f| f.0 == *name) {
                                e.fields.push(((*name).into(), String::new()));
                            }
                        }
                        fields_model(ui, e);
                    }
                }
            }
        }
        "save" => {
            let mut e = s.draft.take().ok_or("not_found")?;
            e.title = ui.get_item_title().to_string();
            e.kind = ui.get_item_kind().to_string();
            e.username = ui.get_item_user().to_string();
            e.password = ui.get_item_password().to_string();
            e.url = ui.get_item_url().to_string();
            e.notes = ui.get_item_notes().to_string();
            e.folder = ui.get_item_folder().to_string();
            e.tags = ui.get_item_tags().to_string();
            e.totp = ui.get_item_totp().to_string();
            e.expiry = ui.get_item_expiry().to_string();
            let id = match core::save_entry(store, e.clone()) {
                Ok(id) => id,
                Err(err) => {
                    s.draft = Some(e);
                    return Err(err);
                }
            };
            let e = core::get_entry(store, id)?;
            show_entry(ui, &mut s, e, false, store);
            refresh(ui, &mut s, store)?;
            msg(ui, "Guardado", "Saved");
        }
        "cancel" => {
            let id = ui.get_selected_id().to_string();
            clear_detail(ui, &mut s);
            if !id.is_empty() {
                show_entry(ui, &mut s, core::get_entry(store, id)?, false, store);
            }
        }
        "reveal" => {
            let next = !ui.get_revealed();
            if next {
                if !ui.get_editing() {
                    let e = core::get_entry(store, ui.get_selected_id().into())?;
                    ui.set_item_password(ss(&e.password));
                }
                s.revealed_at = Some(Instant::now());
            } else if !ui.get_editing() {
                ui.set_item_password("".into());
            }
            ui.set_revealed(next);
        }
        "copy" => {
            if ui.get_editing() {
                return Err("save_first".into());
            }
            core::copy_field(host.clone(), store, ui.get_selected_id().into(), arg.into())?;
            msg(
                ui,
                "Copiado al portapapeles temporal",
                "Copied to expiring clipboard",
            );
        }
        "generate" => {
            if !ui.get_editing() {
                return Err("save_first".into());
            }
            let p = match arg {
                "phrase" => core::generate_passphrase(6)?,
                "pin" => core::generate_pin(6)?,
                _ => core::generate_password(
                    ui.get_password_length() as usize,
                    ui.get_upper(),
                    ui.get_digits(),
                    ui.get_symbols(),
                )?,
            };
            ui.set_item_password(ss(p));
            ui.set_dirty(true);
        }
        "field-edit" => {
            let i = arg.parse::<usize>().map_err(|_| "invalid_data")?;
            let e = s.draft.as_ref().ok_or("not_found")?;
            let (n, v) = e.fields.get(i).ok_or("not_found")?;
            ui.set_field_name(ss(n));
            ui.set_field_value(ss(v));
            s.field_index = Some(i);
        }
        "field-remove" => {
            let i = arg.parse::<usize>().map_err(|_| "invalid_data")?;
            let e = s.draft.as_mut().ok_or("not_found")?;
            if i < e.fields.len() {
                e.fields.remove(i);
                fields_model(ui, e);
                ui.set_dirty(true);
            }
            s.field_index = None;
            ui.set_field_name("".into());
            ui.set_field_value("".into());
        }
        "field-save" => {
            let name = ui.get_field_name().trim().to_string();
            if name.is_empty() {
                return Err("title_required".into());
            }
            let v = ui.get_field_value().to_string();
            let index = s.field_index.take();
            let e = s.draft.as_mut().ok_or("not_found")?;
            if let Some(i) = index {
                if let Some(f) = e.fields.get_mut(i) {
                    *f = (name, v);
                }
            } else {
                e.fields.push((name, v));
            }
            fields_model(ui, e);
            ui.set_dirty(true);
            ui.set_field_name("".into());
            ui.set_field_value("".into());
        }
        "favorite" => {
            core::action(
                store,
                vec![ui.get_selected_id().to_string()],
                if ui.get_selected_favorite() {
                    "unfavorite".into()
                } else {
                    "favorite".into()
                },
                None,
            )?;
            refresh_selected(ui, &mut s, store)?;
            refresh(ui, &mut s, store)?;
        }
        "item-action" | "bulk" => {
            let ids = if cmd == "bulk" {
                s.marked.iter().cloned().collect()
            } else {
                vec![ui.get_selected_id().to_string()]
            };
            if ids.is_empty() {
                return Err("not_found".into());
            }
            let folder = if arg == "move" {
                Some(ui.get_folder_name().trim().to_string())
            } else {
                None
            };
            if arg == "move" && folder.as_ref().is_some_and(|x| x.is_empty()) {
                return Err("title_required".into());
            }
            core::action(store, ids, arg.into(), folder)?;
            s.marked.clear();
            clear_detail(ui, &mut s);
            refresh(ui, &mut s, store)?;
        }
        "folder-add" => {
            core::add_folder(store, ui.get_folder_name().into())?;
            ui.set_folder_name("".into());
            refresh(ui, &mut s, store)?;
        }
        "folder-rename" => {
            let view = ui.get_view();
            let old = view.strip_prefix("f:").ok_or("invalid_data")?;
            let new = ui.get_folder_name().trim().to_string();
            core::rename_folder(store, old.into(), new.clone())?;
            ui.set_view(ss(format!("f:{new}")));
            ui.set_folder_name("".into());
            refresh(ui, &mut s, store)?;
        }
        "folder-delete" => {
            let view = ui.get_view();
            let old = view.strip_prefix("f:").ok_or("invalid_data")?;
            core::delete_folder(store, old.into())?;
            ui.set_view("all".into());
            refresh(ui, &mut s, store)?;
            clear_detail(ui, &mut s);
        }
        "panel" => {
            if !ui.get_unlocked() && !matches!(arg, "vault" | "about" | "feedback") {
                return Err("locked".into());
            }
            if ui.get_editing() {
                clear_detail(ui, &mut s);
            }
            ui.set_panel(ss(arg));
            if arg == "vault" && ui.get_unlocked() {
                refresh(ui, &mut s, store)?;
            }
            if arg == "settings" {
                ui.set_backup_list(strings(core::list_backups(store)?));
            }
        }
        "settings-save" => {
            core::configure_security(
                store,
                ui.get_idle_seconds() as u64,
                ui.get_clipboard_seconds() as u64,
            )?;
            core::configure_backup(store, ui.get_auto_backup());
            s.prefs.idle = ui.get_idle_seconds() as u64;
            s.prefs.clipboard = ui.get_clipboard_seconds() as u64;
            s.prefs.backup = ui.get_auto_backup();
            s.prefs.blur = ui.get_lock_on_blur();
            s.prefs.tray = ui.get_close_to_tray() && ui.get_tray_available();
            if s.prefs.blur {
                browser::disable_browser(host.clone());
            }
            s.persist(store)?;
            msg(ui, "Configuración guardada", "Settings saved");
        }
        "change-password" => {
            let current = ui.get_current_password().to_string();
            let next = ui.get_next_password().to_string();
            ui.set_current_password("".into());
            ui.set_next_password("".into());
            core::change_password(host.clone(), store, current, next)?;
            msg(ui, "Contraseña cambiada", "Password changed");
        }
        "pin-enable" => {
            let current = ui.get_current_password().to_string();
            let pin = ui.get_pin().to_string();
            ui.set_current_password("".into());
            ui.set_pin("".into());
            core::set_pin(store, current, pin)?;
            msg(ui, "PIN temporal activo", "Temporary PIN enabled");
        }
        "pin-disable" => {
            core::disable_pin(store)?;
            msg(ui, "PIN desactivado", "PIN disabled");
        }
        "backups" => ui.set_backup_list(strings(core::list_backups(store)?)),
        "backups-clear" => {
            core::clear_backups(store)?;
            ui.set_backup_list(model(Vec::new()));
        }
        "export" => {
            ui.set_busy(true);
            let path = rfd::FileDialog::new()
                .set_title("Export encrypted vault")
                .set_file_name("DadoPass.dadopass")
                .add_filter("DadoPass", &["dadopass"])
                .save_file();
            ui.set_busy(false);
            if let Some(path) = path {
                core::export_vault(store, path.to_string_lossy().into_owned())?;
                msg(ui, "Copia cifrada exportada", "Encrypted backup exported");
            }
        }
        "import" => {
            let ext = match arg {
                "encrypted" => "dadopass",
                "csv" => "csv",
                "json" => "json",
                "kdbx" => "kdbx",
                _ => return Err("invalid_file".into()),
            };
            ui.set_busy(true);
            let path = rfd::FileDialog::new().add_filter(ext, &[ext]).pick_file();
            ui.set_busy(false);
            if let Some(path) = path {
                let p = ui.get_integration_password().to_string();
                ui.set_integration_password("".into());
                let count =
                    core::import_vault(store, path.to_string_lossy().into_owned(), p, arg.into())?;
                refresh(ui, &mut s, store)?;
                status(
                    ui,
                    format!(
                        "{}: {count}",
                        tr(ui.get_es(), "Entradas importadas", "Imported entries")
                    ),
                );
            }
        }
        "sync" => {
            ui.set_busy(true);
            let path = rfd::FileDialog::new().pick_folder();
            ui.set_busy(false);
            if let Some(path) = path {
                let p = ui.get_integration_password().to_string();
                ui.set_integration_password("".into());
                let result = rt.block_on(integrations::sync_folder(
                    host.clone(),
                    path.to_string_lossy().into_owned(),
                    p,
                ))?;
                refresh(ui, &mut s, store)?;
                status(
                    ui,
                    format!(
                        "{}: {} · {}: {}",
                        tr(ui.get_es(), "Añadidas", "Added"),
                        result.added,
                        tr(ui.get_es(), "Conflictos", "Conflicts"),
                        result.conflicts
                    ),
                );
            }
        }
        "qr" => {
            if !ui.get_editing() {
                return Err("save_first".into());
            }
            ui.set_busy(true);
            let path = rfd::FileDialog::new()
                .add_filter("QR", &["png", "jpg", "jpeg"])
                .pick_file();
            ui.set_busy(false);
            if let Some(path) = path {
                let uri = rt.block_on(integrations::read_totp_qr(
                    host.clone(),
                    path.to_string_lossy().into_owned(),
                ))?;
                ui.set_item_totp(ss(uri));
                ui.set_dirty(true);
            }
        }
        "attachment-add" => {
            ui.set_busy(true);
            let path = rfd::FileDialog::new().pick_file();
            ui.set_busy(false);
            if let Some(path) = path {
                core::attach_file(
                    store,
                    ui.get_selected_id().into(),
                    path.to_string_lossy().into_owned(),
                )?;
                refresh_selected(ui, &mut s, store)?;
            }
        }
        "attachment-remove" => {
            core::remove_attachment(store, ui.get_selected_id().into(), arg.into())?;
            refresh_selected(ui, &mut s, store)?;
        }
        "attachment-export" => {
            let e = core::get_entry(store, ui.get_selected_id().into())?;
            let file = e
                .attachments
                .iter()
                .find(|f| f.id == arg)
                .ok_or("not_found")?;
            ui.set_busy(true);
            let path = rfd::FileDialog::new().set_file_name(&file.name).save_file();
            ui.set_busy(false);
            if let Some(path) = path {
                core::export_attachment(
                    store,
                    e.id.clone(),
                    arg.into(),
                    path.to_string_lossy().into_owned(),
                )?;
            }
        }
        "browser-enable" => {
            if s.prefs.blur {
                return Err("disable_lock_on_blur_first".into());
            }
            rt.block_on(browser::enable_browser(
                host.clone(),
                ui.get_extension_id().trim().to_owned(),
            ))?;
            ui.set_browser_active(true);
            browser::copy_browser_pairing(host.clone())?;
            msg(ui, "Código copiado. Pégalo en la extensión.", "Code copied. Paste it in the extension.");
        }
        "browser-copy" => {
            browser::copy_browser_pairing(host.clone())?;
            msg(
                ui,
                "Código copiado temporalmente",
                "Pairing copied temporarily",
            );
        }
        "browser-disable" => {
            browser::disable_browser(host.clone());
            ui.set_browser_active(false);
        }
        "audit" => {
            clear_detail(ui, &mut s);
            let audit = core::audit(store)?;
            let mut labels: HashMap<String, Vec<String>> = HashMap::new();
            for (rows, label) in [
                (audit.weak, tr(ui.get_es(), "Débil", "Weak")),
                (audit.reused, tr(ui.get_es(), "Reutilizada", "Reused")),
                (audit.old, tr(ui.get_es(), "Antigua", "Old")),
                (audit.duplicates, tr(ui.get_es(), "Duplicada", "Duplicate")),
                (audit.no_totp, tr(ui.get_es(), "Sin TOTP", "No TOTP")),
                (
                    audit.insecure_url,
                    tr(ui.get_es(), "URL insegura", "Insecure URL"),
                ),
            ] {
                for id in rows {
                    labels.entry(id).or_default().push(label.clone());
                }
            }
            ui.set_audit_text(ss(format!(
                "{}: {}",
                tr(ui.get_es(), "Entradas que revisar", "Entries to review"),
                labels.len()
            )));
            ui.set_audit_rows(model(
                s.entries
                    .iter()
                    .filter_map(|e| {
                        labels.get(&e.id).map(|v| VaultRow {
                            id: ss(&e.id),
                            title: ss(&e.title),
                            subtitle: ss(v.join(", ")),
                            kind: ss(&e.kind),
                            favorite: e.favorite,
                            marked: false,
                        })
                    })
                    .collect(),
            ));
            ui.set_panel("audit".into());
        }
        "website" => {
            open::that("https://www.dadoestudio.com/").map_err(|_| "open_failed")?;
        }
        "releases" => {
            open::that("https://github.com/LuisSantiago/DadoPass/releases")
                .map_err(|_| "open_failed")?;
        }
        "updates" => {
            if suite::suite_build_info()["store"] == true {
                ui.set_update_text(ss(tr(
                    ui.get_es(),
                    "Las actualizaciones se gestionan desde Microsoft Store.",
                    "Updates are managed by Microsoft Store.",
                )));
                return Ok(());
            }
            let weak = ui.as_weak();
            let es = ui.get_es();
            ui.set_busy(true);
            rt.spawn(async move {
                let result = suite::suite_releases().await;
                let text = match result {
                    Ok(rows) => {
                        let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
                        let latest = rows
                            .iter()
                            .filter(|r| r["status"] == "published")
                            .filter_map(|r| {
                                r["version"].as_str().and_then(|v| {
                                    semver::Version::parse(v.trim_start_matches('v')).ok()
                                })
                            })
                            .max();
                        match latest {
                            Some(v) if v > current => {
                                format!("{} {v}", tr(es, "Nueva versión:", "New version:"))
                            }
                            Some(_) => tr(
                                es,
                                "La versión instalada está al día según el catálogo.",
                                "Installed version is current according to the catalogue.",
                            ),
                            None => tr(
                                es,
                                "No hay información de versiones compatible.",
                                "No compatible version information.",
                            ),
                        }
                    }
                    Err(_) => tr(
                        es,
                        "No se pudo consultar el catálogo.",
                        "Could not check the catalogue.",
                    ),
                };
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_busy(false);
                    ui.set_update_text(ss(text));
                });
            });
        }
        "feedback-send" => {
            let title = ui.get_feedback_title().trim().to_string();
            let description = ui.get_feedback_message().trim().to_string();
            let email = ui.get_feedback_email().trim().to_string();
            let kind = ui.get_feedback_kind().to_string();
            let es = ui.get_es();
            let weak = ui.as_weak();
            ui.set_busy(true);
            rt.spawn(async move {
                let sent = feedback::submit_feedback(
                    kind,
                    title,
                    description,
                    email,
                    if es { "es".into() } else { "en".into() },
                )
                .await;
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_busy(false);
                    match sent {
                        Ok(()) => {
                            ui.set_feedback_title("".into());
                            ui.set_feedback_message("".into());
                            ui.set_feedback_email("".into());
                            msg(&ui, "Enviado correctamente", "Sent successfully");
                        }
                        Err(err) => error(&ui, &err),
                    }
                });
            });
        }
        _ => return Err("unsupported_action".into()),
    }
    Ok(())
}
pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
    let ui = AppWindow::new()?;
    ui.set_version(ss(env!("CARGO_PKG_VERSION")));
    let root = dirs::data_dir()
        .ok_or("No app data directory")?
        .join("com.dado.pass");
    let store = match core::Store::open(root) {
        Ok(s) => s,
        Err(e) => {
            ui.set_fatal(true);
            ui.set_es(true);
            error(&ui, &e);
            ui.run()?;
            return Ok(());
        }
    };
    let host = AppHandle::new(store);
    let state = Rc::new(RefCell::new(State::new(host.state::<core::Store>())));
    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?,
    );
    let tray =
        if !cfg!(target_os = "linux") || std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some() {
            DadoTray::new().ok()
        } else {
            None
        };
    ui.set_tray_available(tray.is_some());
    apply_prefs(&ui, &state.borrow(), host.state::<core::Store>());
    refresh_profiles(&ui, &mut state.borrow_mut(), host.state::<core::Store>())?;
    crate::suite_native::attach(
        &ui,
        rt.clone(),
        host.state::<core::Store>().root.clone(),
        "DadoPass",
        3,
    );
    let hotkey = HotKey::new(
        Some(
            (if cfg!(target_os = "macos") {
                Modifiers::SUPER
            } else {
                Modifiers::CONTROL
            }) | Modifiers::ALT,
        ),
        Code::KeyP,
    );
    let hotkey_id = hotkey.id();
    let manager = GlobalHotKeyManager::new()
        .ok()
        .filter(|m| m.register(hotkey).is_ok());
    ui.set_hotkey_available(manager.is_some());
    {
        let weak = ui.as_weak();
        let state = state.clone();
        let host = host.clone();
        let rt = rt.clone();
        ui.on_command(move |cmd, arg| {
            if let Some(ui) = weak.upgrade() {
                if let Err(e) = dispatch(&ui, &state, &host, &rt, cmd.as_str(), arg.as_str(), false)
                {
                    error(&ui, &e);
                }
            }
        });
    }
    let running = Arc::new(AtomicBool::new(true));
    let monitor_running = running.clone();
    let monitor_host = host.clone();
    let monitor = std::thread::spawn(move || {
        let mut wall = SystemTime::now();
        while monitor_running.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_secs(2));
            let now = SystemTime::now();
            let interrupted = now
                .duration_since(wall)
                .map_or(true, |gap| gap > Duration::from_secs(8));
            wall = now;
            core::expire(&monitor_host, interrupted);
        }
    });
    {
        let weak = ui.as_weak();
        let state = state.clone();
        let host = host.clone();
        ui.window().on_winit_window_event(move |_, event| {
            if let Some(ui) = weak.upgrade() {
                match event {
                    WindowEvent::Focused(false) => {
                        if !ui.get_busy() && state.try_borrow().is_ok() {
                            if state.borrow().prefs.blur && ui.get_unlocked() {
                                core::secure_lock(&host, host.state::<core::Store>());
                                clear_ui(&ui, &mut state.borrow_mut(), host.state::<core::Store>());
                            } else {
                                ui.set_revealed(false);
                                if !ui.get_editing() {
                                    ui.set_item_password("".into());
                                }
                            }
                        }
                    }
                    WindowEvent::KeyboardInput { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. } => {
                        if ui.get_unlocked() && !ui.get_busy() {
                            host.state::<core::Store>().touch();
                        }
                    }
                    _ => {}
                }
            }
            EventResult::Propagate
        });
    }
    let show = |ui: &AppWindow| {
        let _ = ui.show();
        ui.window().with_winit_window(|window| {
            window.set_minimized(false);
            window.focus_window();
        });
    };
    if let Some(tray) = tray.as_ref() {
        let weak = ui.as_weak();
        tray.on_show_vault(move || {
            if let Some(ui) = weak.upgrade() {
                show(&ui);
            }
        });
        {
            let weak = ui.as_weak();
            let host = host.clone();
            let state = state.clone();
            let rt = rt.clone();
            tray.on_lock_vault(move || {
                if let Some(ui) = weak.upgrade() {
                    let _ = dispatch(&ui, &state, &host, &rt, "lock", "", false);
                }
            });
        }
        let weak = ui.as_weak();
        let host = host.clone();
        let state = state.clone();
        let rt = rt.clone();
        tray.on_quit_vault(move || {
            if let Some(ui) = weak.upgrade() {
                show(&ui);
                let _ = dispatch(&ui, &state, &host, &rt, "exit", "", false);
            }
        });
    }
    {
        let host = host.clone();
        let weak = ui.as_weak();
        let state = state.clone();
        let rt = rt.clone();
        ui.window().on_close_requested(move || {
            if let Some(ui) = weak.upgrade() {
                let _ = dispatch(&ui, &state, &host, &rt, "close-request", "", false);
            }
            CloseRequestResponse::KeepWindowShown
        });
    }
    let timer = slint::Timer::default();
    {
        let weak = ui.as_weak();
        let host = host.clone();
        let state = state.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(500),
            move || {
                if let Some(ui) = weak.upgrade() {
                    let store = host.state::<core::Store>();
                    let Ok(mut s) = state.try_borrow_mut() else {
                        return;
                    };
                    let auth = s.auth_result.as_ref().and_then(|r| match r.try_recv() {
                        Ok(r) => Some(r),
                        Err(std::sync::mpsc::TryRecvError::Empty) => None,
                        Err(_) => Some(Err("unlock_failed".into())),
                    });
                    if let Some(result) = auth {
                        s.auth_result = None;
                        ui.set_busy(false);
                        match result {
                            Ok(()) if store.is_unlocked() => {
                                ui.set_unlocked(true);
                                ui.set_panel("vault".into());
                                ui.set_pin_mode(false);
                                if let Err(e) = refresh(&ui, &mut s, store) {
                                    error(&ui, &e);
                                }
                            }
                            Ok(()) => error(&ui, "locked"),
                            Err(e) => {
                                ui.set_pin_remaining(core::pin_status(store).unwrap_or(0) as i32);
                                if ui.get_pin_remaining() == 0 {
                                    ui.set_pin_mode(false);
                                }
                                error(&ui, &e);
                            }
                        }
                    }
                    if ui.get_unlocked() && !store.is_unlocked() {
                        clear_ui(&ui, &mut s, store);
                    }
                    drop(s);
                    if ui.get_busy() {
                        return;
                    }
                    if ui.get_unlocked() {
                        if state
                            .borrow()
                            .revealed_at
                            .is_some_and(|t| t.elapsed() > Duration::from_secs(15))
                        {
                            ui.set_revealed(false);
                            if !ui.get_editing() {
                                ui.set_item_password("".into());
                            }
                            state.borrow_mut().revealed_at = None;
                        }
                        if !ui.get_editing() && !ui.get_selected_id().is_empty() {
                            let code = core::totp(store, ui.get_selected_id().to_string())
                                .unwrap_or_default();
                            if ui.get_otp() != code {
                                ui.set_otp(ss(code));
                            }
                        }
                        ui.set_browser_active(browser::browser_status(host.clone()));
                        if !ui.get_editing() && browser::take_saved(&host) {
                            if refresh(&ui, &mut state.borrow_mut(), store).is_ok() {
                                msg(&ui, "Acceso guardado desde el navegador", "Login saved from browser");
                            }
                        }
                    }
                    while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
                        if event.id == hotkey_id && event.state == HotKeyState::Pressed {
                            show(&ui);
                        }
                    }
                }
            },
        );
    }
    ui.show()?;
    let result = slint::run_event_loop_until_quit();
    running.store(false, Ordering::Release);
    core::quit(&host);
    let _ = monitor.join();
    drop(manager);
    drop(tray);
    result?;
    Ok(())
}
