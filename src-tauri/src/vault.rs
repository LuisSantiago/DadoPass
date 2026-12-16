use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::{fs, io::{Read, Write}, path::Path};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};
use uuid::Uuid;

pub type R<T> = Result<T, String>;
const MAGIC: &[u8; 8] = b"DADOP001";
const LIMIT: u64 = 64 * 1024 * 1024;
#[derive(Clone, Debug, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Entry {
    #[serde(default)] pub id: String, #[serde(default)] pub title: String, #[serde(default)] pub kind: String, #[serde(default)] pub username: String,
    #[serde(default)] pub password: String, #[serde(default)] pub url: String, #[serde(default)] pub notes: String, #[serde(default)] pub folder: String,
    #[serde(default)] pub tags: String, #[serde(default)] pub totp: String, #[serde(default)] pub favorite: bool, #[serde(default)] pub deleted: bool,
    #[serde(default)] pub created: u64, #[serde(default)] pub updated: u64, #[serde(default)] pub history: Vec<String>,
    #[serde(default)] pub fields: Vec<(String, String)>,
}
#[derive(Clone, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Vault { #[serde(default)] pub entries: Vec<Entry>, #[serde(default)] pub folders: Vec<String> }
#[derive(Serialize)]
pub struct Summary { pub id: String, pub title: String, pub kind: String, pub username: String, pub url: String, pub folder: String, pub tags: String, pub favorite: bool, pub deleted: bool, pub updated: u64 }
impl From<&Entry> for Summary {
    fn from(e: &Entry) -> Self { Self { id:e.id.clone(),title:e.title.clone(),kind:e.kind.clone(),username:e.username.clone(),url:e.url.clone(),folder:e.folder.clone(),tags:e.tags.clone(),favorite:e.favorite,deleted:e.deleted,updated:e.updated } }
}
pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() }
pub fn id() -> String { Uuid::new_v4().to_string() }
pub fn salt() -> [u8;16] { let mut s=[0u8;16]; OsRng.fill_bytes(&mut s); s }
pub fn derive(password: &str, salt: &[u8]) -> R<Zeroizing<[u8;32]>> {
    if password.len()>4096 { return Err("invalid_password".into()); }
    let params=Params::new(65536,3,1,Some(32)).map_err(|_|"crypto")?;
    let mut k=Zeroizing::new([0u8;32]);
    Argon2::new(Algorithm::Argon2id,Version::V0x13,params).hash_password_into(password.as_bytes(),salt,&mut *k).map_err(|_|"crypto")?;
    Ok(k)
}
pub fn seal(v:&Vault,k:&[u8;32],salt:&[u8;16])->R<Vec<u8>> {
    let mut nonce=[0u8;24]; OsRng.fill_bytes(&mut nonce);
    let mut header=Vec::from(MAGIC.as_slice()); header.extend(salt); header.extend(nonce);
    let json=Zeroizing::new(serde_json::to_vec(v).map_err(|_|"invalid_data")?);
    if json.len() as u64 > LIMIT-64 { return Err("file_too_large".into()); }
    let cipher=XChaCha20Poly1305::new(k.into());
    let enc=cipher.encrypt(XNonce::from_slice(&nonce),Payload{msg:&json,aad:&header}).map_err(|_|"crypto")?;
    header.extend(enc); Ok(header)
}
pub fn unseal(bytes:&[u8],password:&str)->R<(Vault,Zeroizing<[u8;32]>,[u8;16])> {
    if bytes.len()<64 || bytes.len() as u64>LIMIT || &bytes[..8]!=MAGIC { return Err("invalid_file".into()); }
    let salt:[u8;16]=bytes[8..24].try_into().map_err(|_|"invalid_file")?;
    let k=derive(password,&salt)?;
    let cipher=XChaCha20Poly1305::new((&*k).into());
    let plain=Zeroizing::new(cipher.decrypt(XNonce::from_slice(&bytes[24..48]),Payload{msg:&bytes[48..],aad:&bytes[..48]}).map_err(|_|"wrong_password")?);
    let v:Vault=serde_json::from_slice(&plain).map_err(|_|"invalid_data")?;
    Ok((v,k,salt))
}
pub fn read(path:&Path)->R<Vec<u8>> {
    let f=fs::File::open(path).map_err(|_|"read_failed")?;
    if !f.metadata().map_err(|_|"read_failed")?.is_file(){return Err("invalid_file".into());}
    let mut data=Vec::new(); f.take(LIMIT+1).read_to_end(&mut data).map_err(|_|"read_failed")?;
    if data.len() as u64>LIMIT { return Err("file_too_large".into()); } Ok(data)
}
pub fn atomic(path:&Path,bytes:&[u8],create:bool)->R<()> {
    let dir=path.parent().ok_or("write_failed")?;
    let mut file=tempfile::NamedTempFile::new_in(dir).map_err(|_|"write_failed")?;
    file.write_all(bytes).and_then(|_|file.as_file().sync_all()).map_err(|_|"write_failed")?;
    if create { file.persist_noclobber(path).map_err(|_|"already_exists")?; }
    else { file.persist(path).map_err(|_|"write_failed")?; }
    #[cfg(unix)] { let _=fs::File::open(dir).and_then(|f| f.sync_all()); }
    Ok(())
}
pub fn import_csv(bytes:&[u8])->R<Vec<Entry>> {
    let mut reader=csv::ReaderBuilder::new().flexible(true).from_reader(bytes);
    let headers=reader.headers().map_err(|_|"invalid_file")?.iter().map(|x|x.trim_start_matches('\u{feff}').to_lowercase()).collect::<Vec<_>>();
    let index=|aliases:&[&str]| headers.iter().position(|h|aliases.contains(&h.as_str()));
    if index(&["password","login_password"]).is_none(){return Err("invalid_file".into());}
    let mut entries=Vec::new();
    for row in reader.records(){
        let row=row.map_err(|_|"invalid_file")?;
        let get=|names:&[&str]|index(names).and_then(|i|row.get(i)).unwrap_or("").to_string();
        let url=get(&["url","login_uri","website"]);
        let mut title=get(&["name","title"]); if title.is_empty(){title=url.clone();} if title.is_empty(){title="Imported".into();}
        let mut e=Entry::default();e.id=id();e.title=title;e.kind="login".into();e.username=get(&["username","login_username"]);e.password=get(&["password","login_password"]);e.url=url;e.notes=get(&["notes","note"]);e.folder=get(&["folder"]);e.totp=get(&["login_totp","totp"]);e.created=now();e.updated=now();entries.push(e);
        if entries.len()>100000{return Err("file_too_large".into());}
    } Ok(entries)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn authenticated_roundtrip() {
        let s=salt();let k=derive("long test passphrase",&s).unwrap();
        let mut e=Entry::default();e.password="secret".into();e.title="test".into();let v=Vault{entries:vec![e],folders:vec![]};
        let b=seal(&v,&k,&s).unwrap(); assert!(!b.windows(6).any(|w|w==b"secret"));
        assert_eq!(unseal(&b,"long test passphrase").unwrap().0.entries[0].password,"secret");
        assert!(unseal(&b,"wrong").is_err()); let mut tampered=b;let n=tampered.len()-1;tampered[n]^=1;assert!(unseal(&tampered,"long test passphrase").is_err());
    }
    #[test] fn nonce_changes(){let s=salt();let k=derive("password",&s).unwrap();let v=Vault::default();assert_ne!(seal(&v,&k,&s).unwrap(),seal(&v,&k,&s).unwrap());}
    #[test] fn csv_import(){let e=import_csv(b"name,url,username,password\nExample,https://example.test,alice,secret\n").unwrap();assert_eq!(e[0].password,"secret");}
}
