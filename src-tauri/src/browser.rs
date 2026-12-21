//! Opt-in loopback bridge; the browser never receives an entire vault.
//! A paired extension can request matching HTTPS logins only. It may create a login after popup confirmation, but cannot unlock,
//! overwrite credentials, enumerate unrelated origins, or request notes, TOTP seeds or attachments.
use crate::{vault::{Entry,R},Store};
use axum::{extract::{DefaultBodyLimit,State},http::{header,HeaderMap,HeaderValue,StatusCode},response::{IntoResponse,Response},routing::post,Json,Router};
use rand::{rngs::OsRng,RngCore};
use serde::{Deserialize,Serialize};
use std::{sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
use subtle::ConstantTimeEq;
#[cfg(not(feature = "native"))]
use tauri::{AppHandle,Manager};
#[cfg(feature = "native")]
use crate::host::AppHandle;
#[cfg(not(feature = "native"))]
use tauri::async_runtime;
#[cfg(feature = "native")]
use crate::host::async_runtime;
use zeroize::Zeroizing;

const LIFETIME:Duration=Duration::from_secs(4*60*60);
#[derive(Default)]
pub struct BrowserBridge(Mutex<Option<Arc<Pair>>>, AtomicBool);
#[cfg(feature = "native")]
pub fn take_saved(app: &AppHandle) -> bool {
    app.state::<BrowserBridge>().1.swap(false, Ordering::AcqRel)
}
struct Pair {
    app:AppHandle,
    id:String,
    origin:String,
    host:String,
    token:Zeroizing<String>,
    started:Instant,
    active:AtomicBool,
    stop:tokio::sync::Notify,
}
impl Pair{
    fn enabled(&self)->bool{self.active.load(Ordering::Acquire)&&self.started.elapsed()<LIFETIME}
    fn stop(&self){self.active.store(false,Ordering::Release);self.stop.notify_one();}
}
impl BrowserBridge{
    pub fn disable(&self){if let Ok(mut g)=self.0.lock(){if let Some(p)=g.take(){p.stop();}}}
    fn replace(&self,p:Arc<Pair>)->R<()>{let mut g=self.0.lock().map_err(|_|"browser_unavailable")?;if let Some(old)=g.replace(p){old.stop();}Ok(())}
    fn active(&self)->bool{self.0.lock().ok().and_then(|g|g.clone()).is_some_and(|p|p.enabled())}
}
#[derive(Serialize)]
pub struct BrowserPairing{pub port:u16}
fn valid_id(id:&str)->bool{id.len()==32&&id.bytes().all(|b|(b'a'..=b'p').contains(&b))}
fn https_origin(raw:&str)->Option<String>{
    let u=reqwest::Url::parse(raw).ok()?;
    if u.scheme()!="https"||u.host_str().is_none()||!u.username().is_empty()||u.password().is_some(){return None;}
    Some(u.origin().ascii_serialization())
}
fn matches(e:&Entry,origin:&str)->bool{
    !e.deleted&&e.kind=="login"&&!e.password.is_empty()&&https_origin(&e.url).as_deref()==Some(origin)
}
fn get<'a>(h:&'a HeaderMap,name:&str)->Option<&'a str>{
    let all=h.get_all(name);let mut values=all.iter();let first=values.next()?.to_str().ok()?;if values.next().is_some(){None}else{Some(first)}
}
fn origin_allowed(expected:&str,h:&HeaderMap)->bool{
    // Chrome can omit Origin on privileged extension requests. In that case the
    // high-entropy secret and explicitly bound extension ID remain mandatory.
    !h.contains_key(header::ORIGIN)||get(h,"origin")==Some(expected)
}
fn credentials_match(host:&str,origin:&str,id:&str,token:&str,h:&HeaderMap)->bool{
    if get(h,"host")!=Some(host)||!origin_allowed(origin,h)||get(h,"x-dado-extension")!=Some(id){return false;}
    get(h,"authorization").and_then(|v|v.strip_prefix("Bearer ")).is_some_and(|value|value.len()==token.len()&&bool::from(value.as_bytes().ct_eq(token.as_bytes())))
}
fn authorized(p:&Pair,h:&HeaderMap)->bool{p.enabled()&&credentials_match(&p.host,&p.origin,&p.id,&p.token,h)}
fn response(p:&Pair,status:StatusCode,data:serde_json::Value)->Response{
    let mut r=(status,Json(data)).into_response();
    let h=r.headers_mut();
    h.insert(header::CACHE_CONTROL,HeaderValue::from_static("no-store"));
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN,HeaderValue::from_str(&p.origin).expect("validated origin"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS,HeaderValue::from_static("nosniff"));
    h.insert(header::VARY,HeaderValue::from_static("Origin"));
    r
}
async fn preflight(State(p):State<Arc<Pair>>,headers:HeaderMap)->Response{
    if !p.enabled()||get(&headers,"origin")!=Some(p.origin.as_str())||get(&headers,"host")!=Some(p.host.as_str()){return StatusCode::FORBIDDEN.into_response();}
    let mut r=StatusCode::NO_CONTENT.into_response();let h=r.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN,HeaderValue::from_str(&p.origin).expect("validated origin"));
    h.insert(header::ACCESS_CONTROL_ALLOW_METHODS,HeaderValue::from_static("POST"));
    h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS,HeaderValue::from_static("Authorization, Content-Type, X-Dado-Extension"));
    h.insert(header::CACHE_CONTROL,HeaderValue::from_static("no-store"));r
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request{action:String,origin:String,id:Option<String>,username:Option<String>,password:Option<String>}
fn new_browser_login(existing:&[Entry],origin:&str,username:&str,password:&str)->R<Entry>{
    if https_origin(origin).as_deref()!=Some(origin)||origin.len()>512||username.len()>1024||username.chars().any(char::is_control)||password.is_empty()||password.len()>2048{return Err("invalid_login".into());}
    if existing.iter().any(|e|!e.deleted&&e.kind=="login"&&e.username==username&&https_origin(&e.url).as_deref()==Some(origin)){return Err("login_exists".into());}
    let now=crate::vault::now();
    let mut entry=Entry::default();
    entry.id=crate::vault::id();
    entry.title=origin.to_owned();
    entry.kind="login".into();
    entry.username=username.to_owned();
    entry.password=password.to_owned();
    entry.url=origin.to_owned();
    entry.created=now;
    entry.updated=now;
    Ok(entry)
}
async fn endpoint(State(p):State<Arc<Pair>>,headers:HeaderMap,Json(req):Json<Request>)->Response{
    let password=req.password.map(Zeroizing::new);
    if !authorized(&p,&headers){return StatusCode::FORBIDDEN.into_response();}
    if req.action=="disconnect"{p.stop();return response(&p,StatusCode::OK,serde_json::json!({"paired":false}));}
    if req.action=="status"{
        let ready=p.app.state::<Store>().peek(|_|Ok(())).is_ok();
        return response(&p,if ready{StatusCode::OK}else{StatusCode::LOCKED},serde_json::json!({"paired":ready,"save_login":ready}));
    }
    let Some(origin)=https_origin(&req.origin).filter(|o|o==&req.origin) else{return response(&p,StatusCode::BAD_REQUEST,serde_json::json!({"error":"https_only"}));};
    let store=p.app.state::<Store>();
    if req.action=="save"{
        let (Some(username),Some(password))=(req.username.as_deref(),password.as_deref()) else {
            return response(&p,StatusCode::BAD_REQUEST,serde_json::json!({"error":"invalid_login"}));
        };
        let saved=store.with(|s|{
            if !p.enabled(){return Err("locked".into());}
            let entry=new_browser_login(&s.vault.entries,&origin,username,password)?;
            let mut next=s.vault.clone();
            next.entries.push(entry);
            store.save(s,next)
        });
        let (status,result)=match saved{
            Ok(())=>{
                p.app.state::<BrowserBridge>().1.store(true, Ordering::Release);
                (StatusCode::CREATED,serde_json::json!({"saved":true}))
            },
            Err(e)=>{
                let (status,error)=match e.as_str(){
                    "locked"=>(StatusCode::LOCKED,"locked"),
                    "login_exists"=>(StatusCode::CONFLICT,"login_exists"),
                    "invalid_login"=>(StatusCode::BAD_REQUEST,"invalid_login"),
                    _=>(StatusCode::INTERNAL_SERVER_ERROR,"save_failed"),
                };
                (status,serde_json::json!({"error":error}))
            }
        };
        return response(&p,status,result);
    }
    let result=match req.action.as_str(){
        "list"=>store.peek(|s|{
            let rows=s.vault.entries.iter().filter(|e|matches(e,&origin)).take(100).map(|e|serde_json::json!({"id":e.id,"title":e.title,"username":e.username})).collect::<Vec<_>>();
            Ok(serde_json::json!({"items":rows}))
        }),
        "fill"=>store.with(|s|{
            let id=req.id.as_deref().ok_or("not_found")?;
            let e=s.vault.entries.iter().find(|e|e.id==id&&matches(e,&origin)).ok_or("not_found")?;
            Ok(serde_json::json!({"username":e.username,"password":e.password}))
        }),
        _=>Err("invalid_request".into())
    };
    if !p.enabled(){return StatusCode::FORBIDDEN.into_response();}
    match result{
        Ok(data)=>response(&p,StatusCode::OK,data),
        Err(e)=>response(&p,if e=="locked"{StatusCode::LOCKED}else{StatusCode::BAD_REQUEST},serde_json::json!({"error":if e=="locked"{"locked"}else{"invalid_request"}}))
    }
}
#[cfg_attr(not(feature = "native"), tauri::command)]
pub async fn enable_browser(app:AppHandle,extension_id:String)->R<BrowserPairing>{
    if !valid_id(&extension_id){return Err("invalid_extension_id".into());}
    let listener=tokio::net::TcpListener::bind(("127.0.0.1",0)).await.map_err(|_|"browser_unavailable")?;
    let port=listener.local_addr().map_err(|_|"browser_unavailable")?.port();
    let mut secret=Zeroizing::new([0u8;32]);OsRng.fill_bytes(&mut *secret);
    let token=Zeroizing::new(data_encoding::BASE64URL_NOPAD.encode(&*secret));
    let p=Arc::new(Pair{app:app.clone(),origin:format!("chrome-extension://{extension_id}"),id:extension_id,host:format!("127.0.0.1:{port}"),token,started:Instant::now(),active:AtomicBool::new(true),stop:tokio::sync::Notify::new()});
    // Serialize enabling against a profile switch or lock.
    app.state::<Store>().with(|_|app.state::<BrowserBridge>().replace(p.clone()))?;
    let router=Router::new().route("/v1/request",post(endpoint).options(preflight)).layer(DefaultBodyLimit::max(4096)).with_state(p.clone());
    async_runtime::spawn(async move{
        let signal=p.clone();
        let _=axum::serve(listener,router).with_graceful_shutdown(async move{
            tokio::select!{_=signal.stop.notified()=>{},_=tokio::time::sleep(LIFETIME)=>{}}
            signal.active.store(false,Ordering::Release);
        }).await;
        p.active.store(false,Ordering::Release);
    });
    Ok(BrowserPairing{port})
}
#[cfg_attr(not(feature = "native"), tauri::command)]
pub fn copy_browser_pairing(app:AppHandle)->R<()>{
    let store=app.state::<Store>();
    let generation=store.with(|_|{
        let bridge=app.state::<BrowserBridge>();
        let pair=bridge.0.lock().map_err(|_|"browser_unavailable")?.clone().filter(|p|p.enabled()).ok_or("browser_unavailable")?;
        let port=pair.host.strip_prefix("127.0.0.1:").ok_or("browser_unavailable")?;
        crate::write_sensitive_clipboard(&app,&store,Zeroizing::new(format!("{port}:{}",pair.token.as_str())))
    })?;
    crate::schedule_clipboard_clear(app.clone(),generation,store.clip_seconds.load(Ordering::Relaxed));Ok(())
}
#[cfg_attr(not(feature = "native"), tauri::command)]
pub fn disable_browser(app:AppHandle){app.state::<BrowserBridge>().disable();}
#[cfg_attr(not(feature = "native"), tauri::command)]
pub fn browser_status(app:AppHandle)->bool{app.state::<BrowserBridge>().active()}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_https_origin(){
        let mut e=Entry::default();e.kind="login".into();e.password="test".into();e.url="https://Example.com:443/account".into();
        assert!(matches(&e,"https://example.com"));for s in ["https://sub.example.com","https://example.com.evil.test","http://example.com","https://example.com:8443"]{assert!(!matches(&e,s));}
        e.deleted=true;assert!(!matches(&e,"https://example.com"));
        assert!(https_origin("https://user:pass@example.com/").is_none());
        assert!(https_origin("http://example.com").is_none());
    }
    #[test]fn reject_unpaired_origins_hosts_and_secrets(){
        let id="abcdefghijklmnopabcdefghijklmnop";let origin=format!("chrome-extension://{id}");let token="synthetic-pair-token";
        let mut h=HeaderMap::new();h.insert("host",HeaderValue::from_static("127.0.0.1:12345"));h.insert("origin",HeaderValue::from_str(&origin).unwrap());h.insert("x-dado-extension",HeaderValue::from_static(id));h.insert("authorization",HeaderValue::from_str(&format!("Bearer {token}")).unwrap());
        assert!(credentials_match("127.0.0.1:12345",&origin,id,token,&h));
        assert!(!credentials_match("127.0.0.1:12346",&origin,id,token,&h));
        assert!(!credentials_match("127.0.0.1:12345",&origin,id,"bad-token",&h));
        h.insert("origin",HeaderValue::from_static("https://example.test"));assert!(!credentials_match("127.0.0.1:12345",&origin,id,token,&h));
        h.remove("origin");assert!(credentials_match("127.0.0.1:12345",&origin,id,token,&h));
        h.append("authorization",HeaderValue::from_static("Bearer other"));assert!(!credentials_match("127.0.0.1:12345",&origin,id,token,&h));
    }
    #[test]fn browser_save_is_create_only_and_origin_bound(){
        let origin="https://example.test";
        let old=new_browser_login(&[],origin,"alice","synthetic").unwrap();
        assert_eq!(old.url,origin);
        assert!(matches(&old,origin));
        assert_eq!(new_browser_login(std::slice::from_ref(&old),origin,"alice","other").err().as_deref(),Some("login_exists"));
        assert!(new_browser_login(std::slice::from_ref(&old),origin,"bob","other").is_ok());
        assert!(new_browser_login(std::slice::from_ref(&old),"https://example.test:8443","alice","other").is_ok());
        assert!(new_browser_login(&[],"http://example.test","alice","other").is_err());
        assert!(new_browser_login(&[],"https://example.test/login","alice","other").is_err());
        assert!(new_browser_login(&[],origin,"alice","").is_err());
        assert!(new_browser_login(&[],origin,"a\nb","other").is_err());
    }
    #[test]fn extension_ids_are_strict(){assert!(valid_id("abcdefghijklmnopabcdefghijklmnop"));assert!(!valid_id("ABCDEFGHIJKLMNOPABCDEFGHIJKLMNOP"));assert!(!valid_id("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaz"));}
}
