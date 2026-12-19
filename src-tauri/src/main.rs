#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod suite;
mod feedback;
mod vault;
mod quick_pin;
mod advanced;
mod browser;
mod integrations;
mod biometric;
use vault::{Entry,Vault,Summary,R};
use std::{fs::{self,File,OpenOptions},path::PathBuf,sync::{Mutex,atomic::{AtomicU64,AtomicBool,Ordering}},time::{Duration,Instant}};
use tauri::{Manager,State,Emitter,AppHandle,menu::{Menu,MenuItem},tray::TrayIconBuilder};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt,ShortcutState,Shortcut};
use fs2::FileExt;
use zeroize::Zeroizing;
use rand::{rngs::OsRng,seq::SliceRandom,Rng};
use hmac::{Hmac,Mac};
use sha1::Sha1;

struct Session { vault:Vault,key:Zeroizing<[u8;32]>,salt:[u8;16],last:Instant }
struct ClipboardLease { generation:u64, text:Option<Zeroizing<String>> }
struct Store { root:PathBuf, path:Mutex<PathBuf>, inner:Mutex<Option<Session>>, clipboard:Mutex<ClipboardLease>, pin:Mutex<Option<quick_pin::QuickPin>>, idle:AtomicU64, clip_seconds:AtomicU64, tray:AtomicBool, automatic_backup:AtomicBool, bio:Mutex<Option<biometric::Lease>>, bio_epoch:AtomicU64, _lock:File }
impl Store {
    fn path(&self)->R<PathBuf>{Ok(self.path.lock().map_err(|_|"locked")?.clone())}
    fn with<T>(&self,f:impl FnOnce(&mut Session)->R<T>)->R<T>{
        let mut g=self.inner.lock().map_err(|_|"locked")?;
        if g.as_ref().is_some_and(|s|s.last.elapsed()>=Duration::from_secs(self.idle.load(Ordering::Relaxed))){return Err("locked".into());}
        let s=g.as_mut().ok_or("locked")?;
        s.last=Instant::now(); f(s)
    }
    fn peek<T>(&self,f:impl FnOnce(&Session)->R<T>)->R<T>{
        let g=self.inner.lock().map_err(|_|"locked")?;
        let s=g.as_ref().filter(|s|s.last.elapsed()<Duration::from_secs(self.idle.load(Ordering::Relaxed))).ok_or("locked")?;
        f(s)
    }
    fn save(&self,s:&mut Session,next:Vault)->R<()>{
        let bytes=vault::seal(&next,&s.key,&s.salt)?;
        if self.automatic_backup.load(Ordering::Relaxed){advanced::backup(&self.path()?)?;}
        vault::atomic(&self.path()?,&bytes,false)?;
        s.vault=next; Ok(())
    }
}
#[tauri::command] fn vault_profiles(store:State<Store>)->R<Vec<String>>{
    let mut ids=vec!["default".to_string()];let root=store.root.join("vaults");
    if root.exists(){for entry in fs::read_dir(root).map_err(|_|"read_failed")?{let entry=entry.map_err(|_|"read_failed")?;let id=entry.file_name().to_string_lossy().to_string();if entry.file_type().map_err(|_|"read_failed")?.is_dir()&&uuid::Uuid::parse_str(&id).is_ok()&&entry.path().join("vault.dadopass").is_file(){ids.push(id);}}}
    ids.sort();Ok(ids)
}
#[tauri::command] fn select_vault(app:AppHandle,store:State<Store>,id:String)->R<bool>{
    let inner=store.inner.lock().map_err(|_|"locked")?;
    if inner.is_some(){return Err("locked".into());}
    app.state::<browser::BrowserBridge>().disable();biometric::invalidate(&store,true);
    let path=if id=="default"{store.root.join("vault.dadopass")}else{
        if uuid::Uuid::parse_str(&id).is_err(){return Err("invalid_data".into());}
        let dir=store.root.join("vaults").join(id);fs::create_dir_all(&dir).map_err(|_|"write_failed")?;
        #[cfg(unix)] {use std::os::unix::fs::PermissionsExt;fs::set_permissions(&dir,fs::Permissions::from_mode(0o700)).map_err(|_|"write_failed")?;}
        dir.join("vault.dadopass")
    };
    let exists=path.exists();*store.path.lock().map_err(|_|"locked")?=path;*store.pin.lock().map_err(|_|"locked")?=None;Ok(exists)
}
#[tauri::command] fn status(store:State<Store>)->R<(bool,bool)>{let g=store.inner.lock().map_err(|_|"locked")?;Ok((store.path()?.exists(),g.as_ref().is_some_and(|s|s.last.elapsed()<Duration::from_secs(store.idle.load(Ordering::Relaxed)))))}
#[tauri::command] fn create_vault(store:State<Store>,password:String)->R<()>{
    let p=Zeroizing::new(password);if p.chars().count()<12{return Err("short_password".into());}
    let mut g=store.inner.lock().map_err(|_|"locked")?; if store.path()?.exists(){return Err("already_exists".into());}
    let salt=vault::salt();let key=vault::derive(&p,&salt)?;let v=Vault::default();
    vault::atomic(&store.path()?,&vault::seal(&v,&key,&salt)?,true)?;
    *g=Some(Session{vault:v,key,salt,last:Instant::now()});Ok(())
}
#[tauri::command] fn unlock(store:State<Store>,password:String)->R<()>{
    let p=Zeroizing::new(password);let mut g=store.inner.lock().map_err(|_|"locked")?;
    let (vault,key,salt)=vault::unseal(&vault::read(&store.path()?)?,&p)?;
    *g=Some(Session{vault,key,salt,last:Instant::now()});Ok(())
}
#[tauri::command] fn pin_status(store:State<Store>)->R<u8>{Ok(store.pin.lock().map_err(|_|"locked")?.as_ref().map(|p|p.remaining()).unwrap_or(0))}
#[tauri::command] fn set_pin(store:State<Store>,master:String,pin:String)->R<()>{
    let master=Zeroizing::new(master);let pin=Zeroizing::new(pin);
    store.with(|s|{vault::unseal(&vault::read(&store.path()?)?,&master)?;
        *store.pin.lock().map_err(|_|"locked")?=Some(quick_pin::QuickPin::new(&pin,&s.key,s.salt)?);Ok(())})
}
#[tauri::command] fn disable_pin(store:State<Store>)->R<()>{*store.pin.lock().map_err(|_|"locked")?=None;Ok(())}
#[tauri::command] fn unlock_pin(store:State<Store>,pin:String)->R<()>{
    let pin=Zeroizing::new(pin);let mut inner=store.inner.lock().map_err(|_|"locked")?;let mut lease=store.pin.lock().map_err(|_|"locked")?;
    let result=lease.as_mut().ok_or("pin_disabled")?.unlock(&pin);
    if lease.as_ref().is_some_and(|p|p.remaining()==0){*lease=None;}
    let (key,salt)=result?;let vault=vault::unseal_key(&vault::read(&store.path()?)?,&key,&salt)?;
    *inner=Some(Session{vault,key,salt,last:Instant::now()});Ok(())
}
#[tauri::command] fn configure_security(store:State<Store>,idle:u64,clipboard:u64)->R<()>{
    if !(60..=3600).contains(&idle)||!(10..=120).contains(&clipboard){return Err("invalid_data".into());}
    store.idle.store(idle,Ordering::Relaxed);store.clip_seconds.store(clipboard,Ordering::Relaxed);Ok(())
}
#[tauri::command] fn lock(app:AppHandle,store:State<Store>)->R<()>{secure_lock(&app,&store);Ok(())}
#[tauri::command] fn list(store:State<Store>)->R<(Vec<Summary>,Vec<String>)>{store.with(|s|Ok((s.vault.entries.iter().map(Summary::from).collect(),s.vault.folders.clone())))}
#[tauri::command] fn get_entry(store:State<Store>,id:String)->R<Entry>{store.with(|s|s.vault.entries.iter().find(|e|e.id==id).cloned().map(|mut e|{for a in &mut e.attachments{use zeroize::Zeroize;a.data.zeroize();}e}).ok_or("not_found".into()))}
#[tauri::command] fn save_entry(store:State<Store>,mut entry:Entry)->R<String>{
    store.with(|s|{
        if entry.title.trim().is_empty(){return Err("title_required".into());}
        let mut next=s.vault.clone();let now=vault::now();
        if let Some(old)=next.entries.iter_mut().find(|e|e.id==entry.id){
            entry.created=old.created;entry.history=old.history.clone();entry.attachments=old.attachments.clone();
            if entry.password!=old.password && !old.password.is_empty(){entry.history.insert(0,old.password.clone());entry.history.truncate(20);}
            entry.updated=now;*old=entry.clone();
        }else{entry.id=vault::id();entry.created=now;entry.updated=now;entry.history.clear();entry.attachments.clear();next.entries.push(entry.clone());}
        if !entry.folder.is_empty()&&!next.folders.contains(&entry.folder){next.folders.push(entry.folder.clone());}
        store.save(s,next)?;Ok(entry.id.clone())
    })
}
#[tauri::command] fn action(store:State<Store>,ids:Vec<String>,op:String,folder:Option<String>)->R<()>{
    store.with(|s|{
        let mut v=s.vault.clone();let ids:std::collections::HashSet<_>=ids.into_iter().collect();
        if op=="deduplicate"{let exact:std::collections::HashSet<_>=advanced::duplicates(&v).into_iter().collect();for e in &mut v.entries{if ids.contains(&e.id)&&exact.contains(&e.id){e.deleted=true;}}}
        else if op=="duplicate"{let copies:Vec<_>=v.entries.iter().filter(|e|!e.deleted&&ids.contains(&e.id)).map(|e|{let mut e=e.clone();e.id=vault::id();e.created=vault::now();e.updated=e.created;e.history.clear();e}).collect();v.entries.extend(copies);}
        else if op=="purge"{v.entries.retain(|e|!(e.deleted&&ids.contains(&e.id)));}
        else{
            if !["trash","restore","favorite","unfavorite","move"].contains(&op.as_str()){return Err("invalid_data".into());}
            for e in &mut v.entries{if ids.contains(&e.id){match op.as_str(){"trash"=>e.deleted=true,"restore"=>e.deleted=false,"favorite"=>e.favorite=true,"unfavorite"=>e.favorite=false,"move"=>e.folder=folder.clone().unwrap_or_default(),_=>{}}}}
            if op=="move"{if let Some(f)=folder{if !f.is_empty()&&!v.folders.contains(&f){v.folders.push(f);}}}
        }store.save(s,v)
    })
}
#[tauri::command] fn add_folder(store:State<Store>,name:String)->R<()>{store.with(|s|{let name=name.trim().to_string();if name.is_empty(){return Err("title_required".into());}let mut v=s.vault.clone();if !v.folders.contains(&name){v.folders.push(name);}store.save(s,v)})}
#[tauri::command] fn rename_folder(store:State<Store>,old:String,name:String)->R<()>{store.with(|s|{
 let name=name.trim().to_string();if name.is_empty()||name.starts_with(&(old.clone()+"/"))||s.vault.folders.contains(&name){return Err("invalid_data".into());}
 let mut v=s.vault.clone();let prefix=old.clone()+"/";let rename=|f:&str|if f==old{name.clone()}else if let Some(tail)=f.strip_prefix(&prefix){format!("{name}/{tail}")}else{f.to_string()};
 for f in &mut v.folders{*f=rename(f);}if v.folders.iter().collect::<std::collections::HashSet<_>>().len()!=v.folders.len(){return Err("invalid_data".into());}
 for e in &mut v.entries{e.folder=rename(&e.folder);}store.save(s,v)
})}
#[tauri::command] fn delete_folder(store:State<Store>,name:String)->R<()>{store.with(|s|{
 let mut v=s.vault.clone();v.folders.retain(|f|f!=&name);for e in &mut v.entries{if e.folder==name{e.folder.clear();}}store.save(s,v)
})}
#[tauri::command] fn export_vault(store:State<Store>,path:String)->R<()>{store.with(|s|vault::atomic(&PathBuf::from(path),&vault::seal(&s.vault,&s.key,&s.salt)?,true))}
#[tauri::command] fn import_vault(store:State<Store>,path:String,password:String,format:String)->R<usize>{
    let p=Zeroizing::new(password);store.with(|s|{
        let bytes=Zeroizing::new(vault::read(&PathBuf::from(path))?);
        let incoming=if format=="csv"{Vault{entries:vault::import_csv(&bytes)?,folders:vec![]}}else if format=="json"{vault::import_json(&bytes)?}else if format=="kdbx"{advanced::import_keepass(&bytes,&p)?}else if format=="encrypted"{vault::unseal(&bytes,&p)?.0}else{return Err("invalid_file".into());};
        let mut v=s.vault.clone();let mut count=0;
        for e in &incoming.entries{let mut e=e.clone();if v.entries.iter().any(|a|a.id==e.id){if v.entries.iter().any(|a|a.id==e.id&&a.updated==e.updated&&a.title==e.title&&a.password==e.password&&a.username==e.username&&a.url==e.url&&a.notes==e.notes&&a.folder==e.folder&&a.tags==e.tags&&a.totp==e.totp&&a.fields==e.fields&&a.kind==e.kind&&a.history==e.history&&a.expiry==e.expiry&&a.attachments==e.attachments&&a.favorite==e.favorite&&a.deleted==e.deleted){continue;}e.id=vault::id();}
            if !e.folder.is_empty()&&!v.folders.contains(&e.folder){v.folders.push(e.folder.clone());}v.entries.push(e);count+=1;}
        for f in &incoming.folders{if !v.folders.contains(f){v.folders.push(f.clone());}}
        store.save(s,v)?;Ok(count)
    })
}
#[tauri::command] fn change_password(app:AppHandle,store:State<Store>,current:String,password:String)->R<()>{
    let p=Zeroizing::new(password);let c=Zeroizing::new(current);if p.chars().count()<12{return Err("short_password".into());}
    store.with(|s|{vault::unseal(&vault::read(&store.path()?)?,&c)?;let salt=vault::salt();let key=vault::derive(&p,&salt)?;
        if store.automatic_backup.load(Ordering::Relaxed){advanced::backup(&store.path()?)?;}vault::atomic(&store.path()?,&vault::seal(&s.vault,&key,&salt)?,false)?;s.key=key;s.salt=salt;app.state::<browser::BrowserBridge>().disable();biometric::invalidate(&store,true);*store.pin.lock().map_err(|_|"locked")?=None;Ok(())})
}
#[tauri::command] fn generate_passphrase(words:usize)->R<String>{advanced::passphrase(words)}
#[tauri::command] fn configure_backup(store:State<Store>,enabled:bool){store.automatic_backup.store(enabled,Ordering::Relaxed);}
#[tauri::command] fn list_backups(store:State<Store>)->R<Vec<String>>{store.with(|_|advanced::backups(&store.path()?))}
#[tauri::command] fn clear_backups(store:State<Store>)->R<()>{store.with(|_|advanced::purge_backups(&store.path()?))}
#[tauri::command] fn attach_file(store:State<Store>,id:String,path:String)->R<()>{store.with(|s|{
    let a=advanced::read_attachment(&PathBuf::from(path))?;let mut next=s.vault.clone();
    let e=next.entries.iter_mut().find(|e|e.id==id&&!e.deleted).ok_or("not_found")?;
    if e.attachments.len()>=20{return Err("file_too_large".into());}e.attachments.push(a);e.updated=vault::now();store.save(s,next)
})}
#[tauri::command] fn remove_attachment(store:State<Store>,id:String,attachment:String)->R<()>{store.with(|s|{
    let mut next=s.vault.clone();let e=next.entries.iter_mut().find(|e|e.id==id&&!e.deleted).ok_or("not_found")?;
    e.attachments.retain(|a|a.id!=attachment);e.updated=vault::now();store.save(s,next)
})}
#[tauri::command] fn export_attachment(store:State<Store>,id:String,attachment:String,path:String)->R<()>{store.with(|s|{
    let e=s.vault.entries.iter().find(|e|e.id==id&&!e.deleted).ok_or("not_found")?;
    let a=e.attachments.iter().find(|a|a.id==attachment).ok_or("not_found")?;
    let bytes=Zeroizing::new(data_encoding::BASE64.decode(a.data.as_bytes()).map_err(|_|"invalid_data")?);
    vault::atomic(&PathBuf::from(path),&bytes,true)
})}
#[tauri::command] fn generate_pin(length:usize)->R<String>{if !(4..=16).contains(&length){return Err("invalid_data".into());}let mut rng=OsRng;Ok((0..length).map(|_|char::from(b'0'+rng.gen_range(0..10))).collect())}
#[tauri::command] fn generate_password(length:usize,upper:bool,digits:bool,symbols:bool)->R<String>{
    if !(12..=128).contains(&length){return Err("invalid_data".into());}
    let sets=[b"abcdefghijklmnopqrstuvwxyz".as_slice(),b"ABCDEFGHIJKLMNOPQRSTUVWXYZ".as_slice(),b"0123456789".as_slice(),b"!@#$%^&*()-_=+[]{}".as_slice()];
    let enabled=[true,upper,digits,symbols];let mut rng=OsRng;let mut pool=Vec::new();let mut out=Vec::new();
    for (set,on) in sets.iter().zip(enabled){if on{pool.extend_from_slice(set);out.push(set[rng.gen_range(0..set.len())]);}}
    while out.len()<length{out.push(pool[rng.gen_range(0..pool.len())]);}out.shuffle(&mut rng);String::from_utf8(out).map_err(|_|"crypto".into())
}
fn code(secret:&str,now:u64)->R<String>{
    let parsed=if secret.starts_with("otpauth://"){
        let uri=reqwest::Url::parse(secret).map_err(|_|"invalid_totp")?;
        if uri.host_str()!=Some("totp"){return Err("invalid_totp".into());}
        let mut key=None;
        for (k,v) in uri.query_pairs(){match k.as_ref(){"secret"=>key=Some(Zeroizing::new(v.into_owned())),"algorithm" if !v.eq_ignore_ascii_case("SHA1")=>return Err("invalid_totp".into()),"digits" if v!="6"=>return Err("invalid_totp".into()),"period" if v!="30"=>return Err("invalid_totp".into()),_=>{}}}
        key.ok_or("invalid_totp")?
    }else{Zeroizing::new(secret.to_string())};
    let text=Zeroizing::new(parsed.chars().filter(|c|!c.is_whitespace()&&*c!='=').collect::<String>().to_uppercase());
    let key=Zeroizing::new(data_encoding::BASE32_NOPAD.decode(text.as_bytes()).map_err(|_|"invalid_totp")?);
    if key.is_empty(){return Err("invalid_totp".into());}
    let mut mac=Hmac::<Sha1>::new_from_slice(&key).map_err(|_|"invalid_totp")?;mac.update(&(now/30).to_be_bytes());let hash=mac.finalize().into_bytes();
    let o=(hash[19]&15)as usize;let n=u32::from_be_bytes(hash[o..o+4].try_into().map_err(|_|"invalid_totp")?)&0x7fffffff;Ok(format!("{:06}",n%1000000))
}
#[tauri::command] fn totp(store:State<Store>,id:String)->R<String>{{let g=store.inner.lock().map_err(|_|"locked")?;let s=g.as_ref().filter(|s|s.last.elapsed()<Duration::from_secs(store.idle.load(Ordering::Relaxed))).ok_or("locked")?;let e=s.vault.entries.iter().find(|e|e.id==id&&!e.deleted).ok_or("not_found")?;code(&e.totp,vault::now())}}
#[tauri::command] fn copy_field(app:AppHandle,store:State<Store>,id:String,field:String)->R<()>{
    let generation=store.with(|s|{
        let e=s.vault.entries.iter().find(|e|e.id==id&&!e.deleted).ok_or("not_found")?;
        let text=Zeroizing::new(match field.as_str(){"username"=>Ok(e.username.clone()),"password"=>Ok(e.password.clone()),"url"=>Ok(e.url.clone()),"database_url"=>integrations::database_url(e),"totp"=>code(&e.totp,vault::now()),"notes"=>Ok(e.notes.clone()),_=>{if let Some(i)=field.strip_prefix("custom:").and_then(|n|n.parse::<usize>().ok()){e.fields.get(i).map(|f|f.1.clone()).ok_or("invalid_data".into())}else if let Some(i)=field.strip_prefix("history:").and_then(|n|n.parse::<usize>().ok()){e.history.get(i).cloned().ok_or("invalid_data".into())}else{Err("invalid_data".into())}}}?);
        write_sensitive_clipboard(&app,&store,text)
    })?;
    schedule_clipboard_clear(app.clone(),generation,store.clip_seconds.load(Ordering::Relaxed));
    Ok(())
}
fn write_sensitive_clipboard(app:&AppHandle,store:&Store,text:Zeroizing<String>)->R<u64>{
    let mut lease=store.clipboard.lock().map_err(|_|"clipboard_failed")?;
    app.clipboard().write_text(text.as_str()).map_err(|_|"clipboard_failed")?;
    lease.generation=lease.generation.wrapping_add(1);lease.text=Some(text);Ok(lease.generation)
}
fn schedule_clipboard_clear(app:AppHandle,generation:u64,timeout:u64){
    std::thread::spawn(move||{std::thread::sleep(Duration::from_secs(timeout));let store=app.state::<Store>();clear_owned_clipboard(&app,&store,Some(generation));});
}

#[derive(serde::Serialize)] struct Audit { weak:Vec<String>, reused:Vec<String>, old:Vec<String>, duplicates:Vec<String>, no_totp:Vec<String>, insecure_url:Vec<String> }
#[tauri::command] fn audit(store:State<Store>)->R<Audit>{store.with(|s|{
    let active:Vec<_>=s.vault.entries.iter().filter(|e|!e.deleted&&!e.password.is_empty()).collect();
    let mut counts=std::collections::HashMap::new();for e in &active{*counts.entry(e.password.as_str()).or_insert(0usize)+=1;}
    Ok(Audit{duplicates:advanced::duplicates(&s.vault),no_totp:active.iter().filter(|e|e.kind=="login"&&e.totp.is_empty()).map(|e|e.id.clone()).collect(),insecure_url:active.iter().filter(|e|e.url.to_ascii_lowercase().starts_with("http://")).map(|e|e.id.clone()).collect(),weak:active.iter().filter(|e|e.password.chars().count()<12||e.password.chars().all(|c|c==e.password.chars().next().unwrap_or(' '))).map(|e|e.id.clone()).collect(),reused:active.iter().filter(|e|counts[e.password.as_str()]>1).map(|e|e.id.clone()).collect(),old:active.iter().filter(|e|vault::now().saturating_sub(e.updated)>365*86400).map(|e|e.id.clone()).collect()})
})}
fn clear_owned_clipboard(app:&AppHandle,store:&Store,generation:Option<u64>){
    if let Ok(mut lease)=store.clipboard.lock(){
        if generation.is_some_and(|id|id!=lease.generation){return;}
        if let Some(text)=lease.text.take(){if app.clipboard().read_text().ok().is_some_and(|value|value==*text){let _=app.clipboard().clear();}}
    }
}
#[tauri::command]
fn quit_application(app:AppHandle,store:State<Store>){secure_lock(&app,&store);biometric::invalidate(&store,true);if let Ok(mut p)=store.pin.lock(){*p=None;}app.exit(0);}
fn secure_lock(app:&AppHandle,store:&Store){if let Ok(mut g)=store.inner.lock(){*g=None;biometric::invalidate(store,false);app.state::<browser::BrowserBridge>().disable();clear_owned_clipboard(app,store,None);}let _=app.emit("vault-locked",());}
fn show_window(app:&AppHandle){if let Some(w)=app.get_webview_window("main"){let _=w.show();let _=w.unminimize();let _=w.set_focus();}}
#[tauri::command] fn close_to_tray(app:AppHandle,store:State<Store>)->R<()>{if !store.tray.load(Ordering::Relaxed){quit_application(app,store);return Ok(());}secure_lock(&app,&store);if let Some(w)=app.get_webview_window("main"){w.hide().map_err(|_|"window_failed")?;}Ok(())}
fn install_tray(app:&tauri::App)->tauri::Result<()>{
    let show=MenuItem::with_id(app,"show","DadoPass",true,None::<&str>)?;
    let lock=MenuItem::with_id(app,"lock","Lock / Bloquear",true,None::<&str>)?;
    let quit=MenuItem::with_id(app,"quit","Quit / Salir",true,None::<&str>)?;
    let menu=Menu::with_items(app,&[&show,&lock,&quit])?;
    let mut tray=TrayIconBuilder::new().menu(&menu).tooltip("DadoPass").on_menu_event(|app,event|{
        match event.id.as_ref(){"show"=>show_window(app),"lock"=>secure_lock(app,&app.state::<Store>()),"quit"=>{let _=app.emit("tray-quit",());},_=>{}}
    });
    if let Some(icon)=app.default_window_icon(){tray=tray.icon(icon.clone());}
    tray.build(app)?;Ok(())
}
fn main(){
    let builder=tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app,_,_|show_window(app))).plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app,_,event|{if event.state()==ShortcutState::Pressed{show_window(app);let _=app.emit("quick-search",());}}).build()).plugin(tauri_plugin_opener::init()).plugin(tauri_plugin_dialog::init()).plugin(tauri_plugin_clipboard_manager::init());
    #[cfg(any(target_os="windows",target_os="macos"))]
    let builder=builder.plugin(tauri_plugin_biometry::init());
    builder.setup(|app|{
            let dir=app.path().app_data_dir()?;fs::create_dir_all(&dir)?; #[cfg(unix)] {use std::os::unix::fs::PermissionsExt;fs::set_permissions(&dir,fs::Permissions::from_mode(0o700))?;}
            let file=OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join("vault.lock"))?;
            file.try_lock_exclusive()?;
            app.manage(browser::BrowserBridge::default());
            app.manage(Store{root:dir.clone(),path:Mutex::new(dir.join("vault.dadopass")),inner:Mutex::new(None),clipboard:Mutex::new(ClipboardLease{generation:0,text:None}),pin:Mutex::new(None),idle:AtomicU64::new(300),clip_seconds:AtomicU64::new(30),tray:AtomicBool::new(false),automatic_backup:AtomicBool::new(true),bio:Mutex::new(None),bio_epoch:AtomicU64::new(0),_lock:file});
            if let Ok(shortcut)="CommandOrControl+Alt+P".parse::<Shortcut>(){let _=app.global_shortcut().register(shortcut);}
            if install_tray(app).is_ok(){app.state::<Store>().tray.store(true,Ordering::Relaxed);}
            let handle=app.handle().clone();
            std::thread::spawn(move||{
                let mut wall=std::time::SystemTime::now();
                loop{
                    std::thread::sleep(Duration::from_secs(2));
                    let now=std::time::SystemTime::now();
                    // A long gap (suspend, hibernate or clock adjustment) invalidates
                    // the session even on systems whose monotonic clock pauses in sleep.
                    let interrupted=now.duration_since(wall).map_or(true,|gap|gap>Duration::from_secs(8));wall=now;
                    let store=handle.state::<Store>();
                    biometric::expire(&store);
                    let expired=if let Ok(mut g)=store.inner.lock(){if interrupted{biometric::invalidate(&store,true);}if g.as_ref().is_some_and(|s|interrupted||s.last.elapsed()>=Duration::from_secs(store.idle.load(Ordering::Relaxed))){*g=None;biometric::invalidate(&store,false);handle.state::<browser::BrowserBridge>().disable();clear_owned_clipboard(&handle,&store,None);true}else{false}}else{false};
                    if expired{let _=handle.emit("vault-locked",());}
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![suite::suite_build_info,suite::suite_releases,feedback::feedback_available,feedback::submit_feedback,browser::enable_browser,browser::disable_browser,browser::browser_status,browser::copy_browser_pairing,integrations::read_totp_qr,integrations::sync_folder,biometric::biometric_status,biometric::enable_biometric,biometric::disable_biometric,biometric::unlock_biometric,quit_application,close_to_tray,pin_status,set_pin,disable_pin,unlock_pin,configure_security,configure_backup,list_backups,clear_backups,generate_passphrase,attach_file,remove_attachment,export_attachment,generate_pin,vault_profiles,select_vault,status,create_vault,unlock,lock,list,get_entry,save_entry,action,add_folder,rename_folder,delete_folder,export_vault,import_vault,change_password,generate_password,totp,copy_field,audit])
        .run(tauri::generate_context!()).expect("DadoPass startup failed");
}
#[cfg(test)] mod tests{#[test] fn totp_vector(){assert_eq!(super::code("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",59).unwrap(),"287082");}}
