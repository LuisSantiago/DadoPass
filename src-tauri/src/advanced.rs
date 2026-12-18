use crate::vault::{self,Entry,Vault,R};
use rand::{rngs::OsRng,Rng};
use std::{fs,path::{Path,PathBuf}};
use zeroize::Zeroizing;

// Public EFF word list: words are selected independently using the OS RNG.
pub fn passphrase(words:usize)->R<String>{
    if !(6..=12).contains(&words){return Err("invalid_data".into());}
    let list:Vec<&str>=include_str!("eff_large_wordlist.txt").lines().filter_map(|line|line.split_whitespace().nth(1)).collect();
    if list.len()!=7776{return Err("invalid_data".into());}
    let mut rng=OsRng;
    Ok((0..words).map(|_|list[rng.gen_range(0..list.len())]).collect::<Vec<_>>().join("-"))
}
pub fn backup_dir(path:&Path)->R<PathBuf>{Ok(path.parent().ok_or("write_failed")?.join("backups"))}
fn snapshots(path:&Path)->R<Vec<PathBuf>>{
    let dir=backup_dir(path)?;
    if !dir.exists(){return Ok(vec![]);}
    let mut files=Vec::new();
    for item in fs::read_dir(dir).map_err(|_|"read_failed")?{
        let item=item.map_err(|_|"read_failed")?;let name=item.file_name();let name=name.to_string_lossy();
        if item.file_type().map_err(|_|"read_failed")?.is_file()&&name.strip_suffix(".dadopass").is_some_and(|s|s.starts_with("daily-")&&s[6..].chars().all(|c|c.is_ascii_digit())){files.push(item.path());}
    }
    files.sort();Ok(files)
}
pub fn backup(path:&Path)->R<()>{
    if !path.is_file(){return Ok(());}
    let dir=backup_dir(path)?;fs::create_dir_all(&dir).map_err(|_|"write_failed")?;
    #[cfg(unix)] {use std::os::unix::fs::PermissionsExt;fs::set_permissions(&dir,fs::Permissions::from_mode(0o700)).map_err(|_|"write_failed")?;}
    let dest=dir.join(format!("daily-{:010}.dadopass",vault::now()/86400));
    if !dest.exists(){vault::atomic(&dest,&vault::read(path)?,true)?;}
    let files=snapshots(path)?;
    let remove=files.len().saturating_sub(7);
    for file in files.iter().take(remove){fs::remove_file(file).map_err(|_|"write_failed")?;}
    Ok(())
}
pub fn backups(path:&Path)->R<Vec<String>>{Ok(snapshots(path)?.into_iter().rev().map(|p|p.to_string_lossy().into_owned()).collect())}
pub fn purge_backups(path:&Path)->R<()>{for p in snapshots(path)?{fs::remove_file(p).map_err(|_|"write_failed")?;}Ok(())}
pub fn exact_duplicate(a:&Entry,b:&Entry)->bool{
 !a.deleted&&!b.deleted&&a.title==b.title&&a.kind==b.kind&&a.username==b.username&&a.password==b.password&&a.url==b.url&&a.notes==b.notes&&a.folder==b.folder&&a.tags==b.tags&&a.totp==b.totp&&a.favorite==b.favorite&&a.history==b.history&&a.fields==b.fields&&a.expiry==b.expiry&&a.attachments==b.attachments
}
pub fn duplicates(v:&Vault)->Vec<String>{
    // Index by non-secret title and user first; verify exact equality before proposing removal.
    let mut groups=std::collections::HashMap::<(&str,&str),Vec<&Entry>>::new();
    let mut out=vec![];
    for e in v.entries.iter().filter(|e|!e.deleted){
        let candidates=groups.entry((e.title.as_str(),e.username.as_str())).or_default();
        if candidates.iter().any(|a|exact_duplicate(a,e)){out.push(e.id.clone());}else{candidates.push(e);}
    }out
}
pub fn import_keepass(bytes:&[u8],password:&str)->R<Vault>{
    let db=keepass::Database::parse(bytes,keepass::DatabaseKey::new().with_password(password)).map_err(|_|"invalid_keepass")?;
    let mut v=Vault::default();
    let recycle=db.recycle_bin().map(|g|g.id());
    fn walk(group:keepass::db::GroupRef<'_>,path:&str,out:&mut Vault,depth:u16,trash:&Option<keepass::db::GroupId>)->R<()>{
        if depth>64{return Err("invalid_data".into());}
        if trash.as_ref()==Some(&group.id()){return Ok(());}
        if !path.is_empty()&&!out.folders.contains(&path.to_string()){out.folders.push(path.to_string());}
        for item in group.entries(){
            let mut e=Entry::default();e.id=vault::id();e.title=item.get_title().unwrap_or("Imported").into();e.kind="login".into();
            e.username=item.get_username().unwrap_or_default().into();e.password=item.get_password().unwrap_or_default().into();e.url=item.get_url().unwrap_or_default().into();
            e.notes=item.get("Notes").unwrap_or_default().into();e.totp=item.get_raw_otp_value().unwrap_or_default().into();e.folder=path.into();e.tags=item.tags.join(", ");e.created=vault::now();e.updated=e.created;
            for k in item.fields.keys(){if !["Title","UserName","Password","URL","Notes","otp"].contains(&k.as_str()){if let Some(value)=item.get(k){e.fields.push((k.clone(),value.to_string()));}}}
            out.entries.push(e);if out.entries.len()>100000{return Err("file_too_large".into());}
        }
        for child in group.groups(){let name=child.name.replace('/',"∕");let name=if name.trim().is_empty(){"Imported".to_string()}else{name};let next=if path.is_empty(){name}else{format!("{path}/{name}")};walk(child,&next,out,depth+1,trash)?;}
        Ok(())
    }
    walk(db.root(),"",&mut v,0,&recycle)?;Ok(v)
}
pub fn read_attachment(path:&Path)->R<crate::vault::Attachment>{
    use std::io::Read;
    let f=fs::File::open(path).map_err(|_|"read_failed")?;
    if !f.metadata().map_err(|_|"read_failed")?.is_file(){return Err("invalid_file".into());}
    let mut data=Zeroizing::new(Vec::new());
    f.take(5*1024*1024+1).read_to_end(&mut *data).map_err(|_|"read_failed")?;
    if data.len()>5*1024*1024{return Err("file_too_large".into());}
    let name=path.file_name().and_then(|n|n.to_str()).ok_or("invalid_file")?.to_string();
    Ok(crate::vault::Attachment{id:vault::id(),name,size:data.len() as u64,data:data_encoding::BASE64.encode(&data)})
}
#[cfg(test)]mod tests{
    #[test]fn generated_words(){let p=super::passphrase(6).unwrap();assert_eq!(p.split('-').count(),6);assert!(super::passphrase(3).is_err());}
    #[test]fn backup_rotation(){let dir=tempfile::tempdir().unwrap();let path=dir.path().join("vault.dadopass");std::fs::write(&path,b"encrypted").unwrap();super::backup(&path).unwrap();super::backup(&path).unwrap();let rows=super::backups(&path).unwrap();assert_eq!(rows.len(),1);assert_eq!(std::fs::read(&rows[0]).unwrap(),b"encrypted");super::purge_backups(&path).unwrap();assert!(super::backups(&path).unwrap().is_empty());}
}
