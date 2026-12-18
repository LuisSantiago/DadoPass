use serde_json::{json, Value};
use std::time::Duration;

#[tauri::command]
pub fn suite_build_info() -> Value {
    json!({"version":env!("CARGO_PKG_VERSION"),"platform":std::env::consts::OS,
        "arch":std::env::consts::ARCH,"build":if cfg!(debug_assertions){"debug"}else{"release"},
        "revision":option_env!("GITHUB_SHA").unwrap_or("local")})
}

#[tauri::command]
pub async fn suite_releases() -> Result<Vec<Value>, String> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none()).build().map_err(|_| "Update client unavailable")?;
    let endpoint = "https://dadoapi.in.com.es//api/records/v1/application_releases?limit=12";
    let mut records = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..5 {
        let mut req = client.get(endpoint);
        if let Some(value) = &cursor { req = req.query(&[("cursor", value)]); }
        let response = req.send().await.map_err(|_| "Update service unavailable")?
            .error_for_status().map_err(|_| "Update service returned an error")?;
        let body: Value = response.json().await.map_err(|_| "Invalid update response")?;
        let next = body.get("records").and_then(Value::as_array).ok_or("Invalid update response")?;
        if next.is_empty() { break; }
        records.extend(next.iter().filter(|r| r.get("application_id").is_some_and(|id| id.as_u64()==Some(3)||id.as_str()==Some("3"))).cloned());
        let next_cursor = body.get("cursor").and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_owned);
        if next_cursor.is_none() || cursor == next_cursor { break; }
        cursor = next_cursor;
    }
    Ok(records)
}
