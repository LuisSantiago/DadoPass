use crate::{vault::{self,Entry,Vault,R},Store};
use fs2::FileExt;
use serde::Serialize;
use std::{fs,io::{Cursor,Read},path::PathBuf};
#[cfg(not(feature = "native"))]
use tauri::{AppHandle,Manager};
#[cfg(feature = "native")]
use crate::host::AppHandle;
#[cfg(not(feature = "native"))]
use tauri::async_runtime;
#[cfg(feature = "native")]
use crate::host::async_runtime;
use zeroize::Zeroizing;

// Read a QR from a user-selected image; no camera permissions or internet access.
#[cfg_attr(not(feature = "native"), tauri::command)]
pub async fn read_totp_qr(app:AppHandle,path:String)->R<String>{
    async_runtime::spawn_blocking(move||{
        let store=app.state::<Store>();store.peek(|_|Ok(()))?;
        let file=fs::File::open(path).map_err(|_|"read_failed")?;
        if !file.metadata().map_err(|_|"read_failed")?.is_file(){return Err("invalid_file".into());}
        let mut bytes=Zeroizing::new(Vec::new());
        file.take(10*1024*1024+1).read_to_end(&mut *bytes).map_err(|_|"read_failed")?;
        if bytes.len()>10*1024*1024{return Err("file_too_large".into());}
        let uri=Zeroizing::new(decode_totp_qr(bytes.as_slice())?);
        store.peek(|_|Ok(uri.to_string()))
    }).await.map_err(|_|"invalid_qr".to_string())?
}
fn decode_totp_qr(bytes:&[u8])->R<String>{
        let mut reader=image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_|"invalid_qr")?;
        if !matches!(reader.format(),Some(image::ImageFormat::Png|image::ImageFormat::Jpeg)){return Err("invalid_qr".into());}
        let mut limits=image::Limits::default();limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);limits.max_alloc=Some(64*1024*1024);reader.limits(limits);
        let img=reader.decode().map_err(|_|"invalid_qr")?.to_luma8();
        let mut img=rqrr::PreparedImage::prepare(img);
        let mut valid:Option<Zeroizing<String>>=None;
        for grid in img.detect_grids(){
            if let Ok((_,data))=grid.decode(){
                let data=Zeroizing::new(data);
                if data.len()<=4096&&data.starts_with("otpauth://totp/")&&crate::code(&data,vault::now()).is_ok(){
                    if valid.is_some(){return Err("multiple_totp_qr".into());}
                    valid=Some(data);
                }
            }
        }
        valid.map(|s|s.to_string()).ok_or("invalid_totp_qr".into())
}
pub fn database_url(e:&Entry)->R<String>{
    if e.kind!="database"{return Err("invalid_data".into());}
    let supported=|s:&str|matches!(s,"postgres"|"postgresql"|"mysql"|"mariadb"|"mssql"|"sqlserver");
    let field=|key:&str|e.fields.iter().find(|(k,_)|k.eq_ignore_ascii_case(key)).map(|(_,v)|v.trim()).unwrap_or("");
    let mut url=if !e.url.trim().is_empty(){
        let u=reqwest::Url::parse(e.url.trim()).map_err(|_|"invalid_database_url")?;
        if !supported(u.scheme())||u.host_str().is_none()||(u.path().trim_matches('/').is_empty()&&!u.query_pairs().any(|(k,v)|k=="database"&&!v.is_empty())){return Err("invalid_database_url".into());}u
    }else{
        let engine=field("Engine").to_ascii_lowercase();
        if !supported(&engine)||field("Host").is_empty()||field("Database").is_empty(){return Err("invalid_database_url".into());}
        let mut u=reqwest::Url::parse(&format!("{engine}://localhost")).map_err(|_|"invalid_database_url")?;
        u.set_host(Some(field("Host"))).map_err(|_|"invalid_database_url")?;
        if !field("Port").is_empty(){let port=field("Port").parse::<u16>().map_err(|_|"invalid_database_url")?;if port==0{return Err("invalid_database_url".into());}u.set_port(Some(port)).map_err(|_|"invalid_database_url")?;}
        u.path_segments_mut().map_err(|_|"invalid_database_url")?.clear().push(field("Database"));u
    };
    url.set_username(&e.username).map_err(|_|"invalid_database_url")?;
    url.set_password(if e.password.is_empty(){None}else{Some(e.password.as_str())}).map_err(|_|"invalid_database_url")?;
    url.set_fragment(None);
    Ok(url.to_string())
}
#[derive(Default,Serialize,Debug)]
pub struct SyncResult{pub added:usize,pub conflicts:usize}
// Every conflicting version survives, including a tombstone. Stable conflict IDs
// prevent duplicate copies on retries or when the other device merges the same pair.
fn version_bytes(e:&Entry)->R<Zeroizing<Vec<u8>>>{Ok(Zeroizing::new(serde_json::to_vec(e).map_err(|_|"invalid_data")?))}
fn conflict_copy(e:&Entry)->R<Entry>{
    let bytes=version_bytes(e)?;
    let mut copy=e.clone();
    copy.id=uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID,bytes.as_slice()).to_string();
    Ok(copy)
}
fn merge(local:&Vault,remote:&Vault)->R<(Vault,SyncResult)>{
    use std::collections::{HashMap,HashSet};
    if local.entries.len().saturating_add(remote.entries.len())>200000{return Err("file_too_large".into());}
    let mut result=local.clone();let mut stats=SyncResult::default();
    let mut indices:HashMap<String,usize>=HashMap::new();
    for (i,e) in result.entries.iter().enumerate(){if e.id.is_empty()||indices.insert(e.id.clone(),i).is_some(){return Err("invalid_data".into());}}
    let mut remote_ids=HashSet::new();
    for e in &remote.entries{
        if e.id.is_empty()||!remote_ids.insert(&e.id){return Err("invalid_data".into());}
        let Some(&i)=indices.get(&e.id) else{indices.insert(e.id.clone(),result.entries.len());result.entries.push(e.clone());stats.added+=1;continue;};
        let current=&result.entries[i];
        let a=version_bytes(current)?;let b=version_bytes(e)?;
        if *a==*b{continue;}
        // Deterministic newest-first tie-breaker, not trust in wall clocks. Keep
        // the other version as a separate entry rather than silently discarding it.
        let incoming_wins=(e.updated,b.as_slice())>(current.updated,a.as_slice());
        let copy=conflict_copy(if incoming_wins{current}else{e})?;
        if incoming_wins{result.entries[i]=e.clone();}
        if let Some(&j)=indices.get(&copy.id){
            if *version_bytes(&result.entries[j])?!=*version_bytes(&copy)?{return Err("sync_conflict_id".into());}
        }else{indices.insert(copy.id.clone(),result.entries.len());result.entries.push(copy);stats.conflicts+=1;}
    }
    let mut folders:HashSet<String>=result.folders.iter().cloned().collect();
    for f in &remote.folders{if folders.insert(f.clone()){result.folders.push(f.clone());}}
    for e in &result.entries{if !e.folder.is_empty()&&folders.insert(e.folder.clone()){result.folders.push(e.folder.clone());}}
    if result.entries.len()>100000{return Err("file_too_large".into());}
    Ok((result,stats))
}
#[cfg_attr(not(feature = "native"), tauri::command)]
pub async fn sync_folder(app:AppHandle,path:String,password:String)->R<SyncResult>{
    let password=Zeroizing::new(password);
    async_runtime::spawn_blocking(move||{
        let store=app.state::<Store>();
        store.with(|s|{
            // Require the currently selected vault's master password, not just its PIN.
            let (_,_,_)=vault::unseal(&vault::read(&store.path()?)?,&password)?;
            let dir=fs::canonicalize(PathBuf::from(path)).map_err(|_|"invalid_folder")?;
            if !dir.is_dir(){return Err("invalid_folder".into());}
            let shared=dir.join("DadoPass.shared.dadopass");let lp=dir.join(".DadoPass.sync.lock");
            for p in [&shared,&lp]{if fs::symlink_metadata(p).is_ok_and(|m|!m.file_type().is_file()){return Err("invalid_file".into());}}
            let lock=fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(lp).map_err(|_|"sync_unavailable")?;
            lock.try_lock_exclusive().map_err(|_|"sync_busy")?;
            let remote=if shared.exists(){Some(vault::unseal(&vault::read(&shared)?,&password)?.0)}else{None};
            let (next,stats)=if let Some(ref other)=remote{merge(&s.vault,other)?}else{(s.vault.clone(),SyncResult::default())};
            // Verify size and encryption before changing either file. If the
            // shared write fails after the local save, a retry remains idempotent.
            let sealed=vault::seal(&next,&s.key,&s.salt)?;
            if remote.is_some(){store.save(s,next)?;}
            vault::atomic(&shared,&sealed,remote.is_none())?;
            Ok(stats)
        })
    }).await.map_err(|_|"sync_unavailable".to_string())?
}
#[cfg(test)]
mod tests{
    use super::*;
    fn entry(id:&str,title:&str,updated:u64)->Entry{let mut e=Entry::default();e.id=id.into();e.title=title.into();e.password=format!("synthetic-{title}");e.updated=updated;e}
    #[test]fn sync_preserves_conflicts_and_converges(){
        let a=Vault{entries:vec![entry("entry","older",1)],folders:vec![]};
        let b=Vault{entries:vec![entry("entry","newer",2)],folders:vec!["Work".into()]};
        let (ab,stats)=merge(&a,&b).unwrap();assert_eq!(stats.conflicts,1);assert_eq!(ab.entries.len(),2);assert_eq!(ab.entries[0].title,"newer");
        let (ba,_)=merge(&b,&ab).unwrap();assert_eq!(ba.entries.len(),2);
        let (again,stats)=merge(&ab,&ba).unwrap();assert_eq!(again.entries.len(),2);assert_eq!(stats.conflicts,0);assert_eq!(stats.added,0);
    }
    #[test]fn conflicting_deletion_preserves_both(){
        let a=entry("entry","example",1);let mut b=a.clone();b.deleted=true;b.updated=2;
        let (merged,_)=merge(&Vault{entries:vec![a],folders:vec![]},&Vault{entries:vec![b],folders:vec![]}).unwrap();
        assert_eq!(merged.entries.len(),2);assert!(merged.entries.iter().any(|e|e.deleted));assert!(merged.entries.iter().any(|e|!e.deleted));
    }
    #[test]fn offline_qr_decodes_only_supported_totp(){
        let bytes=data_encoding::BASE64.decode(include_str!("test_totp_qr.b64").trim().as_bytes()).unwrap();
        let uri=decode_totp_qr(&bytes).unwrap();
        assert_eq!(uri,"otpauth://totp/DadoPass:Synthetic?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=DadoPass");
        assert_eq!(crate::code(&uri,59).unwrap(),"287082");
        assert!(decode_totp_qr(b"not an image").is_err());
    }
    #[test]fn database_components_are_encoded(){
        let mut e=Entry::default();e.kind="database".into();e.username="a@b".into();e.password="p:#/?".into();
        e.fields=vec![("Engine".into(),"postgresql".into()),("Host".into(),"localhost".into()),("Port".into(),"5432".into()),("Database".into(),"space / test".into())];
        let s=database_url(&e).unwrap();assert!(s.contains("a%40b"));assert!(s.contains("p%3A%23%2F%3F"));assert!(s.contains("space%20%2F%20test"));e.kind="note".into();assert!(database_url(&e).is_err());
    }
}
