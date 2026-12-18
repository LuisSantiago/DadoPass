//! Optional, process-session-only OS user verification. The vault key is never
//! persisted via this feature and a frontend boolean can never unlock a vault.
use crate::{vault::{self,R},Session,Store};
use std::{path::PathBuf,sync::atomic::Ordering,time::{Duration,Instant}};
use tauri::{AppHandle,Manager};
use zeroize::Zeroizing;
const MAX_SESSION:Duration=Duration::from_secs(8*60*60);
pub struct Lease{pub key:Zeroizing<[u8;32]>,pub salt:[u8;16],pub path:PathBuf,pub created:Instant}
impl Lease{fn valid(&self,path:&PathBuf)->bool{&self.path==path&&self.created.elapsed()<MAX_SESSION}}
#[cfg(any(target_os="windows",target_os="macos"))]
fn available(app:&AppHandle)->bool{
    use tauri_plugin_biometry::BiometryExt;
    app.biometry().status().is_ok_and(|s|s.is_available)
}
#[cfg(not(any(target_os="windows",target_os="macos")))]
fn available(_:&AppHandle)->bool{false}
#[cfg(any(target_os="windows",target_os="macos"))]
fn verify(app:&AppHandle,lang:&str)->R<()>{
    use tauri_plugin_biometry::{AuthOptions,BiometryExt};
    // Only the authentication API is used. No permission is granted to the
    // renderer to read/write the plugin's persistent storage.
    let reason=match lang{"es"=>"DadoPass · Desbloquear caja fuerte local","fr"=>"DadoPass · Déverrouiller le coffre local","de"=>"DadoPass · Lokalen Tresor entsperren","it"=>"DadoPass · Sbloccare il vault locale","pt"=>"DadoPass · Desbloquear o cofre local",_=>"DadoPass · Unlock the local vault"};
    app.biometry().authenticate(reason.into(),AuthOptions{allow_device_credential:Some(false),..Default::default()}).map_err(|_|"biometric_auth_failed".into())
}
#[cfg(not(any(target_os="windows",target_os="macos")))]
fn verify(_:&AppHandle,_:&str)->R<()>{Err("biometric_unavailable".into())}
pub fn invalidate(store:&Store,remove:bool){
    store.bio_epoch.fetch_add(1,Ordering::AcqRel);
    if remove{if let Ok(mut g)=store.bio.lock(){*g=None;}}
}
pub fn expire(store:&Store){
    if let Ok(mut lease)=store.bio.lock(){if lease.as_ref().is_some_and(|s|s.created.elapsed()>=MAX_SESSION){*lease=None;}}
}
#[tauri::command]
pub async fn biometric_status(app:AppHandle)->R<(bool,bool)>{
    tauri::async_runtime::spawn_blocking(move||{
        let store=app.state::<Store>();let path=store.path()?;
        let enabled=store.bio.lock().map_err(|_|"locked")?.as_ref().is_some_and(|x|x.valid(&path));
        Ok((available(&app),enabled))
    }).await.map_err(|_|"biometric_unavailable".to_string())?
}
#[tauri::command]
pub async fn enable_biometric(app:AppHandle,master:String,lang:String)->R<()>{
    let master=Zeroizing::new(master);
    tauri::async_runtime::spawn_blocking(move||{
        let store=app.state::<Store>();
        if !available(&app){return Err("biometric_unavailable".into());}
        let (path,salt,epoch)=store.with(|s|{
            let path=store.path()?;
            vault::unseal(&vault::read(&path)?,&master)?;
            Ok((path,s.salt,store.bio_epoch.load(Ordering::Acquire)))
        })?;
        drop(master);
        verify(&app,&lang)?;
        // A lock, password change, or profile switch during the prompt cancels it.
        store.with(|s|{
            if store.bio_epoch.load(Ordering::Acquire)!=epoch||store.path()?!=path||s.salt!=salt{return Err("locked".into());}
            let mut bio=store.bio.lock().map_err(|_|"locked")?;
            if store.bio_epoch.load(Ordering::Acquire)!=epoch{return Err("locked".into());}
            *bio=Some(Lease{key:Zeroizing::new(*s.key),salt,path,created:Instant::now()});
            Ok(())
        })
    }).await.map_err(|_|"biometric_auth_failed".to_string())?
}
#[tauri::command]
pub fn disable_biometric(store:tauri::State<Store>){if let Ok(_inner)=store.inner.lock(){invalidate(&store,true);}}
#[tauri::command]
pub async fn unlock_biometric(app:AppHandle,lang:String)->R<()>{
    tauri::async_runtime::spawn_blocking(move||{
        let store=app.state::<Store>();let path=store.path()?;
        let epoch=store.bio_epoch.load(Ordering::Acquire);
        if !store.bio.lock().map_err(|_|"locked")?.as_ref().is_some_and(|b|b.valid(&path)){return Err("biometric_unavailable".into());}
        verify(&app,&lang)?;
        let mut inner=store.inner.lock().map_err(|_|"locked")?;
        if inner.is_some()||store.bio_epoch.load(Ordering::Acquire)!=epoch||store.path()?!=path{return Err("locked".into());}
        let lease=store.bio.lock().map_err(|_|"locked")?;
        let b=lease.as_ref().filter(|b|b.valid(&path)).ok_or("biometric_unavailable")?;
        if store.bio_epoch.load(Ordering::Acquire)!=epoch{return Err("locked".into());}
        let vault=vault::unseal_key(&vault::read(&path)?,&b.key,&b.salt)?;
        *inner=Some(Session{vault,key:Zeroizing::new(*b.key),salt:b.salt,last:Instant::now()});Ok(())
    }).await.map_err(|_|"biometric_auth_failed".to_string())?
}

#[cfg(test)]mod tests{
    #[test]fn lease_only_matches_its_vault_and_expires(){
        let mut b=super::Lease{key:zeroize::Zeroizing::new([0;32]),salt:[0;16],path:std::path::PathBuf::from("first"),created:std::time::Instant::now()};
        assert!(b.valid(&std::path::PathBuf::from("first")));assert!(!b.valid(&std::path::PathBuf::from("second")));
        if let Some(old)=std::time::Instant::now().checked_sub(super::MAX_SESSION+std::time::Duration::from_secs(1)){b.created=old;assert!(!b.valid(&b.path));}
    }
}
