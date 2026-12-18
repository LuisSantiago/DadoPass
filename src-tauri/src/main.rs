#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod suite;
mod vault;
use vault::{Entry,Vault,Summary,R};
use std::{fs::{self,File,OpenOptions},path::PathBuf,sync::Mutex,time::{Duration,Instant}};
use tauri::{Manager,State,Emitter,AppHandle};
use tauri_plugin_clipboard_manager::ClipboardExt;
use fs2::FileExt;
use zeroize::Zeroizing;
use rand::{rngs::OsRng,seq::SliceRandom,Rng};
use hmac::{Hmac,Mac};
use sha1::Sha1;

struct Session { vault:Vault,key:Zeroizing<[u8;32]>,salt:[u8;16],last:Instant }
struct ClipboardLease { generation:u64, text:Option<Zeroizing<String>> }
struct Store { path:PathBuf, inner:Mutex<Option<Session>>, clipboard:Mutex<ClipboardLease>, _lock:File }
impl Store {
    fn with<T>(&self,f:impl FnOnce(&mut Session)->R<T>)->R<T>{
        let mut g=self.inner.lock().map_err(|_|"locked")?;
        if g.as_ref().is_some_and(|s|s.last.elapsed()>=Duration::from_secs(300)){return Err("locked".into());}
        let s=g.as_mut().ok_or("locked")?;
        s.last=Instant::now(); f(s)
    }
    fn save(&self,s:&mut Session,next:Vault)->R<()>{
        vault::atomic(&self.path,&vault::seal(&next,&s.key,&s.salt)?,false)?;
        s.vault=next; Ok(())
    }
}
#[tauri::command] fn status(store:State<Store>)->R<(bool,bool)>{let mut g=store.inner.lock().map_err(|_|"locked")?;if g.as_ref().is_some_and(|s|s.last.elapsed()>=Duration::from_secs(300)){*g=None;}Ok((store.path.exists(),g.is_some()))}
#[tauri::command] fn create_vault(store:State<Store>,password:String)->R<()>{
    let p=Zeroizing::new(password);if p.chars().count()<12{return Err("short_password".into());}
    let mut g=store.inner.lock().map_err(|_|"locked")?; if store.path.exists(){return Err("already_exists".into());}
    let salt=vault::salt();let key=vault::derive(&p,&salt)?;let v=Vault::default();
    vault::atomic(&store.path,&vault::seal(&v,&key,&salt)?,true)?;
    *g=Some(Session{vault:v,key,salt,last:Instant::now()});Ok(())
}
#[tauri::command] fn unlock(store:State<Store>,password:String)->R<()>{
    let p=Zeroizing::new(password);let mut g=store.inner.lock().map_err(|_|"locked")?;
    let (vault,key,salt)=vault::unseal(&vault::read(&store.path)?,&p)?;
    *g=Some(Session{vault,key,salt,last:Instant::now()});Ok(())
}
#[tauri::command] fn lock(app:AppHandle,store:State<Store>)->R<()>{*store.inner.lock().map_err(|_|"locked")?=None;clear_owned_clipboard(&app,&store,None);Ok(())}
#[tauri::command] fn list(store:State<Store>)->R<(Vec<Summary>,Vec<String>)>{store.with(|s|Ok((s.vault.entries.iter().map(Summary::from).collect(),s.vault.folders.clone())))}
#[tauri::command] fn get_entry(store:State<Store>,id:String)->R<Entry>{store.with(|s|s.vault.entries.iter().find(|e|e.id==id).cloned().ok_or("not_found".into()))}
#[tauri::command] fn save_entry(store:State<Store>,mut entry:Entry)->R<String>{
    store.with(|s|{
        if entry.title.trim().is_empty(){return Err("title_required".into());}
        let mut next=s.vault.clone();let now=vault::now();
        if let Some(old)=next.entries.iter_mut().find(|e|e.id==entry.id){
            entry.created=old.created;entry.history=old.history.clone();
            if entry.password!=old.password && !old.password.is_empty(){entry.history.insert(0,old.password.clone());entry.history.truncate(20);}
            entry.updated=now;*old=entry.clone();
        }else{entry.id=vault::id();entry.created=now;entry.updated=now;entry.history.clear();next.entries.push(entry.clone());}
        if !entry.folder.is_empty()&&!next.folders.contains(&entry.folder){next.folders.push(entry.folder.clone());}
        store.save(s,next)?;Ok(entry.id.clone())
    })
}
#[tauri::command] fn action(store:State<Store>,ids:Vec<String>,op:String,folder:Option<String>)->R<()>{
    store.with(|s|{
        let mut v=s.vault.clone();let ids:std::collections::HashSet<_>=ids.into_iter().collect();
        if op=="purge"{v.entries.retain(|e|!(e.deleted&&ids.contains(&e.id)));}
        else{
            if !["trash","restore","favorite","unfavorite","move"].contains(&op.as_str()){return Err("invalid_data".into());}
            for e in &mut v.entries{if ids.contains(&e.id){match op.as_str(){"trash"=>e.deleted=true,"restore"=>e.deleted=false,"favorite"=>e.favorite=true,"unfavorite"=>e.favorite=false,"move"=>e.folder=folder.clone().unwrap_or_default(),_=>{}}}}
            if op=="move"{if let Some(f)=folder{if !f.is_empty()&&!v.folders.contains(&f){v.folders.push(f);}}}
        }store.save(s,v)
    })
}
#[tauri::command] fn add_folder(store:State<Store>,name:String)->R<()>{store.with(|s|{let name=name.trim().to_string();if name.is_empty(){return Err("title_required".into());}let mut v=s.vault.clone();if !v.folders.contains(&name){v.folders.push(name);}store.save(s,v)})}
#[tauri::command] fn rename_folder(store:State<Store>,old:String,name:String)->R<()>{store.with(|s|{let name=name.trim().to_string();if name.is_empty()||s.vault.folders.contains(&name){return Err("invalid_data".into());}let mut v=s.vault.clone();for f in &mut v.folders{if *f==old{*f=name.clone();}}for e in &mut v.entries{if e.folder==old{e.folder=name.clone();}}store.save(s,v)})}
#[tauri::command] fn delete_folder(store:State<Store>,name:String)->R<()>{store.with(|s|{let mut v=s.vault.clone();v.folders.retain(|f|f!=&name);for e in &mut v.entries{if e.folder==name{e.folder.clear();}}store.save(s,v)})}
#[tauri::command] fn export_vault(store:State<Store>,path:String)->R<()>{store.with(|s|vault::atomic(&PathBuf::from(path),&vault::seal(&s.vault,&s.key,&s.salt)?,true))}
#[tauri::command] fn import_vault(store:State<Store>,path:String,password:String,format:String)->R<usize>{
    let p=Zeroizing::new(password);store.with(|s|{
        let bytes=Zeroizing::new(vault::read(&PathBuf::from(path))?);
        let incoming=if format=="csv"{Vault{entries:vault::import_csv(&bytes)?,folders:vec![]}}else if format=="encrypted"{vault::unseal(&bytes,&p)?.0}else{return Err("invalid_file".into());};
        let mut v=s.vault.clone();let mut count=0;
        for e in &incoming.entries{let mut e=e.clone();if v.entries.iter().any(|a|a.id==e.id){if v.entries.iter().any(|a|a.id==e.id&&a.updated==e.updated&&a.title==e.title&&a.password==e.password&&a.username==e.username&&a.url==e.url&&a.notes==e.notes&&a.folder==e.folder&&a.tags==e.tags&&a.totp==e.totp&&a.fields==e.fields&&a.kind==e.kind&&a.history==e.history&&a.favorite==e.favorite&&a.deleted==e.deleted){continue;}e.id=vault::id();}
            if !e.folder.is_empty()&&!v.folders.contains(&e.folder){v.folders.push(e.folder.clone());}v.entries.push(e);count+=1;}
        for f in &incoming.folders{if !v.folders.contains(f){v.folders.push(f.clone());}}
        store.save(s,v)?;Ok(count)
    })
}
#[tauri::command] fn change_password(store:State<Store>,current:String,password:String)->R<()>{
    let p=Zeroizing::new(password);let c=Zeroizing::new(current);if p.chars().count()<12{return Err("short_password".into());}
    store.with(|s|{vault::unseal(&vault::read(&store.path)?,&c)?;let salt=vault::salt();let key=vault::derive(&p,&salt)?;
        vault::atomic(&store.path,&vault::seal(&s.vault,&key,&salt)?,false)?;s.key=key;s.salt=salt;Ok(())})
}
#[tauri::command] fn generate_password(length:usize,upper:bool,digits:bool,symbols:bool)->R<String>{
    if !(12..=128).contains(&length){return Err("invalid_data".into());}
    let sets=[b"abcdefghijklmnopqrstuvwxyz".as_slice(),b"ABCDEFGHIJKLMNOPQRSTUVWXYZ".as_slice(),b"0123456789".as_slice(),b"!@#$%^&*()-_=+[]{}".as_slice()];
    let enabled=[true,upper,digits,symbols];let mut rng=OsRng;let mut pool=Vec::new();let mut out=Vec::new();
    for (set,on) in sets.iter().zip(enabled){if on{pool.extend_from_slice(set);out.push(set[rng.gen_range(0..set.len())]);}}
    while out.len()<length{out.push(pool[rng.gen_range(0..pool.len())]);}out.shuffle(&mut rng);String::from_utf8(out).map_err(|_|"crypto".into())
}
fn code(secret:&str,now:u64)->R<String>{
    let text=Zeroizing::new(secret.chars().filter(|c|!c.is_whitespace()&&*c!='=').collect::<String>().to_uppercase());
    let key=Zeroizing::new(data_encoding::BASE32_NOPAD.decode(text.as_bytes()).map_err(|_|"invalid_totp")?);
    if key.is_empty(){return Err("invalid_totp".into());}
    let mut mac=Hmac::<Sha1>::new_from_slice(&key).map_err(|_|"invalid_totp")?;mac.update(&(now/30).to_be_bytes());let hash=mac.finalize().into_bytes();
    let o=(hash[19]&15)as usize;let n=u32::from_be_bytes(hash[o..o+4].try_into().map_err(|_|"invalid_totp")?)&0x7fffffff;Ok(format!("{:06}",n%1000000))
}
#[tauri::command] fn totp(store:State<Store>,id:String)->R<String>{store.with(|s|{let e=s.vault.entries.iter().find(|e|e.id==id).ok_or("not_found")?;code(&e.totp,vault::now())})}
#[tauri::command] fn copy_field(app:AppHandle,store:State<Store>,id:String,field:String)->R<()>{
    let text=Zeroizing::new(store.with(|s|{let e=s.vault.entries.iter().find(|e|e.id==id).ok_or("not_found")?;match field.as_str(){"username"=>Ok(e.username.clone()),"password"=>Ok(e.password.clone()),"url"=>Ok(e.url.clone()),"totp"=>code(&e.totp,vault::now()),_=>Err("invalid_data".into())}})?);
    let generation={
        let mut lease=store.clipboard.lock().map_err(|_|"clipboard_failed")?;
        app.clipboard().write_text(text.as_str()).map_err(|_|"clipboard_failed")?;
        lease.generation=lease.generation.wrapping_add(1);lease.text=Some(text);lease.generation
    };
    std::thread::spawn(move||{std::thread::sleep(Duration::from_secs(30));let store=app.state::<Store>();clear_owned_clipboard(&app,&store,Some(generation));});
    Ok(())
}
#[derive(serde::Serialize)] struct Audit { weak:Vec<String>, reused:Vec<String>, old:Vec<String> }
#[tauri::command] fn audit(store:State<Store>)->R<Audit>{store.with(|s|{
    let active:Vec<_>=s.vault.entries.iter().filter(|e|!e.deleted&&!e.password.is_empty()).collect();
    let mut counts=std::collections::HashMap::new();for e in &active{*counts.entry(e.password.as_str()).or_insert(0usize)+=1;}
    Ok(Audit{weak:active.iter().filter(|e|e.password.chars().count()<12||e.password.chars().all(|c|c==e.password.chars().next().unwrap_or(' '))).map(|e|e.id.clone()).collect(),reused:active.iter().filter(|e|counts[e.password.as_str()]>1).map(|e|e.id.clone()).collect(),old:active.iter().filter(|e|vault::now().saturating_sub(e.updated)>365*86400).map(|e|e.id.clone()).collect()})
})}
fn clear_owned_clipboard(app:&AppHandle,store:&Store,generation:Option<u64>){
    if let Ok(mut lease)=store.clipboard.lock(){
        if generation.is_some_and(|id|id!=lease.generation){return;}
        if let Some(text)=lease.text.take(){if app.clipboard().read_text().ok().is_some_and(|value|value==*text){let _=app.clipboard().clear();}}
    }
}
#[tauri::command]
fn quit_application(app:AppHandle,store:State<Store>){if let Ok(mut g)=store.inner.lock(){*g=None;}clear_owned_clipboard(&app,&store,None);app.exit(0);}
fn main(){
    tauri::Builder::default().plugin(tauri_plugin_opener::init()).plugin(tauri_plugin_dialog::init()).plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app|{
            let dir=app.path().app_data_dir()?;fs::create_dir_all(&dir)?; #[cfg(unix)] {use std::os::unix::fs::PermissionsExt;fs::set_permissions(&dir,fs::Permissions::from_mode(0o700))?;}
            let file=OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join("vault.lock"))?;
            file.try_lock_exclusive()?;
            app.manage(Store{path:dir.join("vault.dadopass"),inner:Mutex::new(None),clipboard:Mutex::new(ClipboardLease{generation:0,text:None}),_lock:file});
            let handle=app.handle().clone();
            std::thread::spawn(move||loop{
                std::thread::sleep(Duration::from_secs(2));
                let store=handle.state::<Store>();
                if let Ok(mut g)=store.inner.lock(){if g.as_ref().is_some_and(|s|s.last.elapsed()>=Duration::from_secs(300)){*g=None;let _=handle.emit("vault-locked",());}};
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![suite::suite_build_info,suite::suite_releases,quit_application,status,create_vault,unlock,lock,list,get_entry,save_entry,action,add_folder,rename_folder,delete_folder,export_vault,import_vault,change_password,generate_password,totp,copy_field,audit])
        .run(tauri::generate_context!()).expect("DadoPass startup failed");
}
#[cfg(test)] mod tests{#[test] fn totp_vector(){assert_eq!(super::code("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",59).unwrap(),"287082");}}
