//! Native host commands adapted from the existing DadoPass backend.
//! The encrypted file format, KDF, atomic writes and backup routines are shared verbatim.
use crate::{advanced, browser, host::AppHandle, integrations, quick_pin, vault};
use fs2::FileExt;
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, seq::SliceRandom, Rng};
use sha1::Sha1;
use std::{
    fs::{self, File, OpenOptions},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use vault::{Entry, Summary, Vault, R};
use zeroize::Zeroizing;

pub(crate) struct Session {
    pub(crate) vault: Vault,
    pub(crate) key: Zeroizing<[u8; 32]>,
    pub(crate) salt: [u8; 16],
    last: Instant,
}
struct ClipboardLease {
    generation: u64,
    text: Option<Zeroizing<String>>,
}
pub(crate) struct Store {
    pub(crate) root: PathBuf,
    path: Mutex<PathBuf>,
    inner: Mutex<Option<Session>>,
    clipboard: Mutex<ClipboardLease>,
    pin: Mutex<Option<quick_pin::QuickPin>>,
    idle: AtomicU64,
    pub(crate) clip_seconds: AtomicU64,
    automatic_backup: AtomicBool,
    _lock: File,
}
impl Store {
    pub(crate) fn path(&self) -> R<PathBuf> {
        Ok(self.path.lock().map_err(|_| "locked")?.clone())
    }
    pub(crate) fn with<T>(&self, f: impl FnOnce(&mut Session) -> R<T>) -> R<T> {
        let mut g = self.inner.lock().map_err(|_| "locked")?;
        if g.as_ref().is_some_and(|s| {
            s.last.elapsed() >= Duration::from_secs(self.idle.load(Ordering::Relaxed))
        }) {
            return Err("locked".into());
        }
        let s = g.as_mut().ok_or("locked")?;
        s.last = Instant::now();
        f(s)
    }
    pub(crate) fn peek<T>(&self, f: impl FnOnce(&Session) -> R<T>) -> R<T> {
        let g = self.inner.lock().map_err(|_| "locked")?;
        let s = g
            .as_ref()
            .filter(|s| s.last.elapsed() < Duration::from_secs(self.idle.load(Ordering::Relaxed)))
            .ok_or("locked")?;
        f(s)
    }
    pub(crate) fn save(&self, s: &mut Session, next: Vault) -> R<()> {
        let bytes = vault::seal(&next, &s.key, &s.salt)?;
        if self.automatic_backup.load(Ordering::Relaxed) {
            advanced::backup(&self.path()?)?;
        }
        vault::atomic(&self.path()?, &bytes, false)?;
        s.vault = next;
        Ok(())
    }
}
pub(crate) fn vault_profiles(store: &Store) -> R<Vec<String>> {
    let mut ids = vec!["default".to_string()];
    let root = store.root.join("vaults");
    if root.exists() {
        for entry in fs::read_dir(root).map_err(|_| "read_failed")? {
            let entry = entry.map_err(|_| "read_failed")?;
            let id = entry.file_name().to_string_lossy().to_string();
            if entry.file_type().map_err(|_| "read_failed")?.is_dir()
                && uuid::Uuid::parse_str(&id).is_ok()
                && entry.path().join("vault.dadopass").is_file()
            {
                ids.push(id);
            }
        }
    }
    ids.sort();
    Ok(ids)
}
pub(crate) fn select_vault(app: AppHandle, store: &Store, id: String) -> R<bool> {
    let inner = store.inner.lock().map_err(|_| "locked")?;
    if inner.is_some() {
        return Err("locked".into());
    }
    app.state::<browser::BrowserBridge>().disable();
    let path = if id == "default" {
        store.root.join("vault.dadopass")
    } else {
        if uuid::Uuid::parse_str(&id).is_err() {
            return Err("invalid_data".into());
        }
        let dir = store.root.join("vaults").join(id);
        fs::create_dir_all(&dir).map_err(|_| "write_failed")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
                .map_err(|_| "write_failed")?;
        }
        dir.join("vault.dadopass")
    };
    let exists = path.exists();
    *store.path.lock().map_err(|_| "locked")? = path;
    *store.pin.lock().map_err(|_| "locked")? = None;
    Ok(exists)
}
pub(crate) fn status(store: &Store) -> R<(bool, bool)> {
    let g = store.inner.lock().map_err(|_| "locked")?;
    Ok((
        store.path()?.exists(),
        g.as_ref().is_some_and(|s| {
            s.last.elapsed() < Duration::from_secs(store.idle.load(Ordering::Relaxed))
        }),
    ))
}
pub(crate) fn create_vault(store: &Store, password: String) -> R<()> {
    let p = Zeroizing::new(password);
    if p.chars().count() < 12 {
        return Err("short_password".into());
    }
    let mut g = store.inner.lock().map_err(|_| "locked")?;
    if store.path()?.exists() {
        return Err("already_exists".into());
    }
    let salt = vault::salt();
    let key = vault::derive(&p, &salt)?;
    let v = Vault::default();
    vault::atomic(&store.path()?, &vault::seal(&v, &key, &salt)?, true)?;
    *g = Some(Session {
        vault: v,
        key,
        salt,
        last: Instant::now(),
    });
    Ok(())
}
pub(crate) fn unlock(store: &Store, password: String) -> R<()> {
    let p = Zeroizing::new(password);
    let mut g = store.inner.lock().map_err(|_| "locked")?;
    let (vault, key, salt) = vault::unseal(&vault::read(&store.path()?)?, &p)?;
    *g = Some(Session {
        vault,
        key,
        salt,
        last: Instant::now(),
    });
    Ok(())
}
pub(crate) fn pin_status(store: &Store) -> R<u8> {
    Ok(store
        .pin
        .lock()
        .map_err(|_| "locked")?
        .as_ref()
        .map(|p| p.remaining())
        .unwrap_or(0))
}
pub(crate) fn set_pin(store: &Store, master: String, pin: String) -> R<()> {
    let master = Zeroizing::new(master);
    let pin = Zeroizing::new(pin);
    store.with(|s| {
        vault::unseal(&vault::read(&store.path()?)?, &master)?;
        *store.pin.lock().map_err(|_| "locked")? =
            Some(quick_pin::QuickPin::new(&pin, &s.key, s.salt)?);
        Ok(())
    })
}
pub(crate) fn disable_pin(store: &Store) -> R<()> {
    *store.pin.lock().map_err(|_| "locked")? = None;
    Ok(())
}
pub(crate) fn unlock_pin(store: &Store, pin: String) -> R<()> {
    let pin = Zeroizing::new(pin);
    let mut inner = store.inner.lock().map_err(|_| "locked")?;
    let mut lease = store.pin.lock().map_err(|_| "locked")?;
    let result = lease.as_mut().ok_or("pin_disabled")?.unlock(&pin);
    if lease.as_ref().is_some_and(|p| p.remaining() == 0) {
        *lease = None;
    }
    let (key, salt) = result?;
    let vault = vault::unseal_key(&vault::read(&store.path()?)?, &key, &salt)?;
    *inner = Some(Session {
        vault,
        key,
        salt,
        last: Instant::now(),
    });
    Ok(())
}
pub(crate) fn configure_security(store: &Store, idle: u64, clipboard: u64) -> R<()> {
    if !(60..=3600).contains(&idle) || !(10..=120).contains(&clipboard) {
        return Err("invalid_data".into());
    }
    store.idle.store(idle, Ordering::Relaxed);
    store.clip_seconds.store(clipboard, Ordering::Relaxed);
    Ok(())
}
pub(crate) fn list(store: &Store) -> R<(Vec<Summary>, Vec<String>)> {
    store.with(|s| {
        Ok((
            s.vault.entries.iter().map(Summary::from).collect(),
            s.vault.folders.clone(),
        ))
    })
}
pub(crate) fn get_entry(store: &Store, id: String) -> R<Entry> {
    store.with(|s| {
        s.vault
            .entries
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .map(|mut e| {
                for a in &mut e.attachments {
                    use zeroize::Zeroize;
                    a.data.zeroize();
                }
                e
            })
            .ok_or("not_found".into())
    })
}
pub(crate) fn save_entry(store: &Store, mut entry: Entry) -> R<String> {
    store.with(|s| {
        if entry.title.trim().is_empty() {
            return Err("title_required".into());
        }
        let mut next = s.vault.clone();
        let now = vault::now();
        if let Some(old) = next.entries.iter_mut().find(|e| e.id == entry.id) {
            entry.created = old.created;
            entry.history = old.history.clone();
            entry.attachments = old.attachments.clone();
            if entry.password != old.password && !old.password.is_empty() {
                entry.history.insert(0, old.password.clone());
                entry.history.truncate(20);
            }
            entry.updated = now;
            *old = entry.clone();
        } else {
            entry.id = vault::id();
            entry.created = now;
            entry.updated = now;
            entry.history.clear();
            entry.attachments.clear();
            next.entries.push(entry.clone());
        }
        if !entry.folder.is_empty() && !next.folders.contains(&entry.folder) {
            next.folders.push(entry.folder.clone());
        }
        store.save(s, next)?;
        Ok(entry.id.clone())
    })
}
pub(crate) fn action(store: &Store, ids: Vec<String>, op: String, folder: Option<String>) -> R<()> {
    store.with(|s| {
        let mut v = s.vault.clone();
        let ids: std::collections::HashSet<_> = ids.into_iter().collect();
        if op == "deduplicate" {
            let exact: std::collections::HashSet<_> =
                advanced::duplicates(&v).into_iter().collect();
            for e in &mut v.entries {
                if ids.contains(&e.id) && exact.contains(&e.id) {
                    e.deleted = true;
                }
            }
        } else if op == "duplicate" {
            let copies: Vec<_> = v
                .entries
                .iter()
                .filter(|e| !e.deleted && ids.contains(&e.id))
                .map(|e| {
                    let mut e = e.clone();
                    e.id = vault::id();
                    e.created = vault::now();
                    e.updated = e.created;
                    e.history.clear();
                    e
                })
                .collect();
            v.entries.extend(copies);
        } else if op == "purge" {
            v.entries.retain(|e| !(e.deleted && ids.contains(&e.id)));
        } else {
            if !["trash", "restore", "favorite", "unfavorite", "move"].contains(&op.as_str()) {
                return Err("invalid_data".into());
            }
            for e in &mut v.entries {
                if ids.contains(&e.id) {
                    match op.as_str() {
                        "trash" => e.deleted = true,
                        "restore" => e.deleted = false,
                        "favorite" => e.favorite = true,
                        "unfavorite" => e.favorite = false,
                        "move" => e.folder = folder.clone().unwrap_or_default(),
                        _ => {}
                    }
                }
            }
            if op == "move" {
                if let Some(f) = folder {
                    if !f.is_empty() && !v.folders.contains(&f) {
                        v.folders.push(f);
                    }
                }
            }
        }
        store.save(s, v)
    })
}
pub(crate) fn add_folder(store: &Store, name: String) -> R<()> {
    store.with(|s| {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err("title_required".into());
        }
        let mut v = s.vault.clone();
        if !v.folders.contains(&name) {
            v.folders.push(name);
        }
        store.save(s, v)
    })
}
pub(crate) fn rename_folder(store: &Store, old: String, name: String) -> R<()> {
    store.with(|s| {
        let name = name.trim().to_string();
        if name.is_empty()
            || name.starts_with(&(old.clone() + "/"))
            || s.vault.folders.contains(&name)
        {
            return Err("invalid_data".into());
        }
        let mut v = s.vault.clone();
        let prefix = old.clone() + "/";
        let rename = |f: &str| {
            if f == old {
                name.clone()
            } else if let Some(tail) = f.strip_prefix(&prefix) {
                format!("{name}/{tail}")
            } else {
                f.to_string()
            }
        };
        for f in &mut v.folders {
            *f = rename(f);
        }
        if v.folders
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != v.folders.len()
        {
            return Err("invalid_data".into());
        }
        for e in &mut v.entries {
            e.folder = rename(&e.folder);
        }
        store.save(s, v)
    })
}
pub(crate) fn delete_folder(store: &Store, name: String) -> R<()> {
    store.with(|s| {
        let mut v = s.vault.clone();
        v.folders.retain(|f| f != &name);
        for e in &mut v.entries {
            if e.folder == name {
                e.folder.clear();
            }
        }
        store.save(s, v)
    })
}
pub(crate) fn export_vault(store: &Store, path: String) -> R<()> {
    store.with(|s| {
        vault::atomic(
            &PathBuf::from(path),
            &vault::seal(&s.vault, &s.key, &s.salt)?,
            true,
        )
    })
}
pub(crate) fn import_vault(
    store: &Store,
    path: String,
    password: String,
    format: String,
) -> R<usize> {
    let p = Zeroizing::new(password);
    store.with(|s| {
        let bytes = Zeroizing::new(vault::read(&PathBuf::from(path))?);
        let incoming = if format == "csv" {
            Vault {
                entries: vault::import_csv(&bytes)?,
                folders: vec![],
            }
        } else if format == "json" {
            vault::import_json(&bytes)?
        } else if format == "kdbx" {
            advanced::import_keepass(&bytes, &p)?
        } else if format == "encrypted" {
            vault::unseal(&bytes, &p)?.0
        } else {
            return Err("invalid_file".into());
        };
        let mut v = s.vault.clone();
        let mut count = 0;
        for e in &incoming.entries {
            let mut e = e.clone();
            if v.entries.iter().any(|a| a.id == e.id) {
                if v.entries.iter().any(|a| {
                    a.id == e.id
                        && a.updated == e.updated
                        && a.title == e.title
                        && a.password == e.password
                        && a.username == e.username
                        && a.url == e.url
                        && a.notes == e.notes
                        && a.folder == e.folder
                        && a.tags == e.tags
                        && a.totp == e.totp
                        && a.fields == e.fields
                        && a.kind == e.kind
                        && a.history == e.history
                        && a.expiry == e.expiry
                        && a.attachments == e.attachments
                        && a.favorite == e.favorite
                        && a.deleted == e.deleted
                }) {
                    continue;
                }
                e.id = vault::id();
            }
            if !e.folder.is_empty() && !v.folders.contains(&e.folder) {
                v.folders.push(e.folder.clone());
            }
            v.entries.push(e);
            count += 1;
        }
        for f in &incoming.folders {
            if !v.folders.contains(f) {
                v.folders.push(f.clone());
            }
        }
        store.save(s, v)?;
        Ok(count)
    })
}
pub(crate) fn change_password(
    app: AppHandle,
    store: &Store,
    current: String,
    password: String,
) -> R<()> {
    let p = Zeroizing::new(password);
    let c = Zeroizing::new(current);
    if p.chars().count() < 12 {
        return Err("short_password".into());
    }
    store.with(|s| {
        vault::unseal(&vault::read(&store.path()?)?, &c)?;
        let salt = vault::salt();
        let key = vault::derive(&p, &salt)?;
        if store.automatic_backup.load(Ordering::Relaxed) {
            advanced::backup(&store.path()?)?;
        }
        vault::atomic(&store.path()?, &vault::seal(&s.vault, &key, &salt)?, false)?;
        s.key = key;
        s.salt = salt;
        app.state::<browser::BrowserBridge>().disable();
        *store.pin.lock().map_err(|_| "locked")? = None;
        Ok(())
    })
}
pub(crate) fn generate_passphrase(words: usize) -> R<String> {
    advanced::passphrase(words)
}
pub(crate) fn configure_backup(store: &Store, enabled: bool) {
    store.automatic_backup.store(enabled, Ordering::Relaxed);
}
pub(crate) fn list_backups(store: &Store) -> R<Vec<String>> {
    store.with(|_| advanced::backups(&store.path()?))
}
pub(crate) fn clear_backups(store: &Store) -> R<()> {
    store.with(|_| advanced::purge_backups(&store.path()?))
}
pub(crate) fn attach_file(store: &Store, id: String, path: String) -> R<()> {
    store.with(|s| {
        let a = advanced::read_attachment(&PathBuf::from(path))?;
        let mut next = s.vault.clone();
        let e = next
            .entries
            .iter_mut()
            .find(|e| e.id == id && !e.deleted)
            .ok_or("not_found")?;
        if e.attachments.len() >= 20 {
            return Err("file_too_large".into());
        }
        e.attachments.push(a);
        e.updated = vault::now();
        store.save(s, next)
    })
}
pub(crate) fn remove_attachment(store: &Store, id: String, attachment: String) -> R<()> {
    store.with(|s| {
        let mut next = s.vault.clone();
        let e = next
            .entries
            .iter_mut()
            .find(|e| e.id == id && !e.deleted)
            .ok_or("not_found")?;
        e.attachments.retain(|a| a.id != attachment);
        e.updated = vault::now();
        store.save(s, next)
    })
}
pub(crate) fn export_attachment(
    store: &Store,
    id: String,
    attachment: String,
    path: String,
) -> R<()> {
    store.with(|s| {
        let e = s
            .vault
            .entries
            .iter()
            .find(|e| e.id == id && !e.deleted)
            .ok_or("not_found")?;
        let a = e
            .attachments
            .iter()
            .find(|a| a.id == attachment)
            .ok_or("not_found")?;
        let bytes = Zeroizing::new(
            data_encoding::BASE64
                .decode(a.data.as_bytes())
                .map_err(|_| "invalid_data")?,
        );
        vault::atomic(&PathBuf::from(path), &bytes, true)
    })
}
pub(crate) fn generate_pin(length: usize) -> R<String> {
    if !(4..=16).contains(&length) {
        return Err("invalid_data".into());
    }
    let mut rng = OsRng;
    Ok((0..length)
        .map(|_| char::from(b'0' + rng.gen_range(0..10)))
        .collect())
}
pub(crate) fn generate_password(
    length: usize,
    upper: bool,
    digits: bool,
    symbols: bool,
) -> R<String> {
    if !(12..=128).contains(&length) {
        return Err("invalid_data".into());
    }
    let sets = [
        b"abcdefghijklmnopqrstuvwxyz".as_slice(),
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ".as_slice(),
        b"0123456789".as_slice(),
        b"!@#$%^&*()-_=+[]{}".as_slice(),
    ];
    let enabled = [true, upper, digits, symbols];
    let mut rng = OsRng;
    let mut pool = Vec::new();
    let mut out = Vec::new();
    for (set, on) in sets.iter().zip(enabled) {
        if on {
            pool.extend_from_slice(set);
            out.push(set[rng.gen_range(0..set.len())]);
        }
    }
    while out.len() < length {
        out.push(pool[rng.gen_range(0..pool.len())]);
    }
    out.shuffle(&mut rng);
    String::from_utf8(out).map_err(|_| "crypto".into())
}
pub(crate) fn code(secret: &str, now: u64) -> R<String> {
    let parsed = if secret.starts_with("otpauth://") {
        let uri = reqwest::Url::parse(secret).map_err(|_| "invalid_totp")?;
        if uri.host_str() != Some("totp") {
            return Err("invalid_totp".into());
        }
        let mut key = None;
        for (k, v) in uri.query_pairs() {
            match k.as_ref() {
                "secret" => key = Some(Zeroizing::new(v.into_owned())),
                "algorithm" if !v.eq_ignore_ascii_case("SHA1") => return Err("invalid_totp".into()),
                "digits" if v != "6" => return Err("invalid_totp".into()),
                "period" if v != "30" => return Err("invalid_totp".into()),
                _ => {}
            }
        }
        key.ok_or("invalid_totp")?
    } else {
        Zeroizing::new(secret.to_string())
    };
    let text = Zeroizing::new(
        parsed
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '=')
            .collect::<String>()
            .to_uppercase(),
    );
    let key = Zeroizing::new(
        data_encoding::BASE32_NOPAD
            .decode(text.as_bytes())
            .map_err(|_| "invalid_totp")?,
    );
    if key.is_empty() {
        return Err("invalid_totp".into());
    }
    let mut mac = Hmac::<Sha1>::new_from_slice(&key).map_err(|_| "invalid_totp")?;
    mac.update(&(now / 30).to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let o = (hash[19] & 15) as usize;
    let n = u32::from_be_bytes(hash[o..o + 4].try_into().map_err(|_| "invalid_totp")?) & 0x7fffffff;
    Ok(format!("{:06}", n % 1000000))
}
pub(crate) fn totp(store: &Store, id: String) -> R<String> {
    {
        let g = store.inner.lock().map_err(|_| "locked")?;
        let s = g
            .as_ref()
            .filter(|s| s.last.elapsed() < Duration::from_secs(store.idle.load(Ordering::Relaxed)))
            .ok_or("locked")?;
        let e = s
            .vault
            .entries
            .iter()
            .find(|e| e.id == id && !e.deleted)
            .ok_or("not_found")?;
        code(&e.totp, vault::now())
    }
}
pub(crate) fn copy_field(app: AppHandle, store: &Store, id: String, field: String) -> R<()> {
    let generation = store.with(|s| {
        let e = s
            .vault
            .entries
            .iter()
            .find(|e| e.id == id && !e.deleted)
            .ok_or("not_found")?;
        let text = Zeroizing::new(match field.as_str() {
            "username" => Ok(e.username.clone()),
            "password" => Ok(e.password.clone()),
            "url" => Ok(e.url.clone()),
            "database_url" => integrations::database_url(e),
            "totp" => code(&e.totp, vault::now()),
            "notes" => Ok(e.notes.clone()),
            _ => {
                if let Some(i) = field
                    .strip_prefix("custom:")
                    .and_then(|n| n.parse::<usize>().ok())
                {
                    e.fields
                        .get(i)
                        .map(|f| f.1.clone())
                        .ok_or("invalid_data".into())
                } else if let Some(i) = field
                    .strip_prefix("history:")
                    .and_then(|n| n.parse::<usize>().ok())
                {
                    e.history.get(i).cloned().ok_or("invalid_data".into())
                } else {
                    Err("invalid_data".into())
                }
            }
        }?);
        write_sensitive_clipboard(&app, &store, text)
    })?;
    schedule_clipboard_clear(
        app.clone(),
        generation,
        store.clip_seconds.load(Ordering::Relaxed),
    );
    Ok(())
}
pub(crate) fn write_sensitive_clipboard(
    app: &AppHandle,
    store: &Store,
    text: Zeroizing<String>,
) -> R<u64> {
    let mut lease = store.clipboard.lock().map_err(|_| "clipboard_failed")?;
    app.clipboard()
        .write_text(text.as_str())
        .map_err(|_| "clipboard_failed")?;
    lease.generation = lease.generation.wrapping_add(1);
    lease.text = Some(text);
    Ok(lease.generation)
}
pub(crate) fn schedule_clipboard_clear(app: AppHandle, generation: u64, timeout: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(timeout));
        let store = app.state::<Store>();
        clear_owned_clipboard(&app, store, Some(generation));
    });
}

#[derive(serde::Serialize)]
pub(crate) struct Audit {
    pub weak: Vec<String>,
    pub reused: Vec<String>,
    pub old: Vec<String>,
    pub duplicates: Vec<String>,
    pub no_totp: Vec<String>,
    pub insecure_url: Vec<String>,
}
pub(crate) fn audit(store: &Store) -> R<Audit> {
    store.with(|s| {
        let active: Vec<_> = s
            .vault
            .entries
            .iter()
            .filter(|e| !e.deleted && !e.password.is_empty())
            .collect();
        let mut counts = std::collections::HashMap::new();
        for e in &active {
            *counts.entry(e.password.as_str()).or_insert(0usize) += 1;
        }
        Ok(Audit {
            duplicates: advanced::duplicates(&s.vault),
            no_totp: active
                .iter()
                .filter(|e| e.kind == "login" && e.totp.is_empty())
                .map(|e| e.id.clone())
                .collect(),
            insecure_url: active
                .iter()
                .filter(|e| e.url.to_ascii_lowercase().starts_with("http://"))
                .map(|e| e.id.clone())
                .collect(),
            weak: active
                .iter()
                .filter(|e| {
                    e.password.chars().count() < 12
                        || e.password
                            .chars()
                            .all(|c| c == e.password.chars().next().unwrap_or(' '))
                })
                .map(|e| e.id.clone())
                .collect(),
            reused: active
                .iter()
                .filter(|e| counts[e.password.as_str()] > 1)
                .map(|e| e.id.clone())
                .collect(),
            old: active
                .iter()
                .filter(|e| vault::now().saturating_sub(e.updated) > 365 * 86400)
                .map(|e| e.id.clone())
                .collect(),
        })
    })
}
pub(crate) fn clear_owned_clipboard(app: &AppHandle, store: &Store, generation: Option<u64>) {
    if let Ok(mut lease) = store.clipboard.lock() {
        if generation.is_some_and(|id| id != lease.generation) {
            return;
        }
        if let Some(text) = lease.text.take() {
            if app
                .clipboard()
                .read_text()
                .ok()
                .is_some_and(|value| value == *text)
            {
                let _ = app.clipboard().clear();
            }
        }
    }
}

impl Store {
    pub(crate) fn open(root: PathBuf) -> R<Self> {
        fs::create_dir_all(&root).map_err(|_| "write_failed")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700))
                .map_err(|_| "write_failed")?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("vault.lock"))
            .map_err(|_| "write_failed")?;
        FileExt::try_lock_exclusive(&file).map_err(|_| "another_instance")?;
        Ok(Self {
            root: root.clone(),
            path: Mutex::new(root.join("vault.dadopass")),
            inner: Mutex::new(None),
            clipboard: Mutex::new(ClipboardLease {
                generation: 0,
                text: None,
            }),
            pin: Mutex::new(None),
            idle: AtomicU64::new(300),
            clip_seconds: AtomicU64::new(30),
            automatic_backup: AtomicBool::new(true),
            _lock: file,
        })
    }
    pub(crate) fn is_unlocked(&self) -> bool {
        self.peek(|_| Ok(())).is_ok()
    }
    pub(crate) fn touch(&self) {
        let _ = self.with(|_| Ok(()));
    }
}
pub(crate) fn secure_lock(app: &AppHandle, store: &Store) {
    if let Ok(mut g) = store.inner.lock() {
        *g = None;
        app.state::<browser::BrowserBridge>().disable();
        clear_owned_clipboard(app, store, None);
    }
}
pub(crate) fn expire(app: &AppHandle, interrupted: bool) {
    let store = app.state::<Store>();
    if let Ok(mut g) = store.inner.lock() {
        if interrupted {
            if let Ok(mut pin) = store.pin.lock() {
                *pin = None;
            }
        }
        if g.as_ref().is_some_and(|s| {
            interrupted
                || s.last.elapsed() >= Duration::from_secs(store.idle.load(Ordering::Relaxed))
        }) {
            *g = None;
            app.state::<browser::BrowserBridge>().disable();
            clear_owned_clipboard(app, store, None);
        }
    }
}
pub(crate) fn quit(app: &AppHandle) {
    let store = app.state::<Store>();
    secure_lock(app, store);
    if let Ok(mut p) = store.pin.lock() {
        *p = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn totp_vector() {
        assert_eq!(
            code("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ", 59).unwrap(),
            "287082"
        );
    }
    #[test]
    fn existing_vault_roundtrip_and_lock() {
        let dir = tempfile::tempdir().unwrap();
        let password = "native-fixture-not-a-real-password";
        let salt = vault::salt();
        let key = vault::derive(password, &salt).unwrap();
        let mut original = Vault::default();
        let mut item = Entry::default();
        item.id = "fixture".into();
        item.title = "Existing entry".into();
        item.password = "synthetic".into();
        item.kind = "login".into();
        original.entries.push(item);
        let path = dir.path().join("vault.dadopass");
        let bytes = vault::seal(&original, &key, &salt).unwrap();
        vault::atomic(&path, &bytes, true).unwrap();
        let host = AppHandle::new(Store::open(dir.path().into()).unwrap());
        let store = host.state::<Store>();
        assert!(Store::open(dir.path().into()).is_err());
        assert!(unlock(store, "incorrect".into()).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        unlock(store, password.into()).unwrap();
        assert_eq!(list(store).unwrap().0.len(), 1);
        let mut edited = get_entry(store, "fixture".into()).unwrap();
        edited.title = "Edited natively".into();
        save_entry(store, edited).unwrap();
        secure_lock(&host, store);
        assert!(!store.is_unlocked());
        assert!(get_entry(store, "fixture".into()).is_err());
        let (after, _, _) = vault::unseal(&vault::read(&path).unwrap(), password).unwrap();
        assert_eq!(after.entries[0].title, "Edited natively");
        assert_eq!(after.entries[0].password, "synthetic");
    }
}
