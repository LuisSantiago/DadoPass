use serde_json::{json, Value};
use std::time::Duration;

// A packaged Win32 app is updated by the Store, not by a downloaded installer.
#[cfg(target_os = "windows")]
fn packaged() -> bool {
    #[link(name = "kernel32")]
    extern "system" { fn GetCurrentPackageFullName(length: *mut u32, name: *mut u16) -> i32; }
    let mut length = 0u32;
    // ERROR_INSUFFICIENT_BUFFER (122) means a package identity exists.
    unsafe { GetCurrentPackageFullName(&mut length, std::ptr::null_mut()) == 122 }
}
#[cfg(not(target_os = "windows"))]
fn packaged() -> bool { false }


#[cfg_attr(not(feature = "native"), tauri::command)]
pub fn suite_build_info() -> Value {
    json!({"version":env!("CARGO_PKG_VERSION"),"platform":std::env::consts::OS,
        "arch":std::env::consts::ARCH,"build":if cfg!(debug_assertions){"debug"}else{"release"},
        "store":packaged(),"revision":option_env!("GITHUB_SHA").unwrap_or("local")})
}

#[cfg_attr(not(feature = "native"), tauri::command)]
pub async fn suite_releases() -> Result<Vec<Value>, String> {
    // Limit the entire catalogue lookup, including pagination, so startup
    // remains responsive even if the server is unavailable.
    fetch_releases().await
}

async fn fetch_releases() -> Result<Vec<Value>, String> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none()).build().map_err(|_| "Update client unavailable")?;
    let endpoint = "https://dadoapi.in.com.es/api/records/v1/application_releases?limit=12";
    let start = std::time::Instant::now();
    let mut records = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..10 {
        let remaining = Duration::from_secs(5).checked_sub(start.elapsed()).ok_or("Update check timed out")?;
        let mut req = client.get(endpoint).timeout(remaining);
        if let Some(value) = &cursor { req = req.query(&[("cursor", value)]); }
        let response = req.send().await.map_err(|_| "Update service unavailable")?
            .error_for_status().map_err(|_| "Update service returned an error")?;
        let body: Value = response.json().await.map_err(|_| "Invalid update response")?;
        let next = body.get("records").and_then(Value::as_array).ok_or("Invalid update response")?;
        if next.is_empty() { return Ok(records); }
        records.extend(next.iter().filter(|r| r.get("application_id").is_some_and(|id| id.as_u64()==Some(3)||id.as_str()==Some("3"))).cloned());
        if next.len() < 12 { return Ok(records); }
        let next_cursor = body.get("cursor").and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_owned);
        if next_cursor.is_none() { return Ok(records); }
        if cursor == next_cursor { return Err("Update catalogue repeated a cursor".into()); }
        cursor = next_cursor;
    }
    Err("Update catalogue could not be read completely".into())
}
