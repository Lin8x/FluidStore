//! What the window needs on Android, where files, icons and updates work through the system.
use crate::Engine;
use fluidstore_core::fluid;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

type Wry = tauri::Wry;

/// Runs one of PhonePlugin.kt's commands away from the main thread.
async fn ask(app: AppHandle, what: &'static str, with: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<fluidstore_phone::Handle<Wry>>().ask::<Value>(what, with)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "phone:org.example.app" to that app's icon.
#[tauri::command]
pub async fn app_icon(app: AppHandle, path: String) -> Result<String, String> {
    let id = path.strip_prefix("phone:").ok_or("not an icon")?.to_string();
    ask(app, "icon", json!({ "id": id })).await.map(|v| v["value"].as_str().unwrap_or("").into())
}

#[tauri::command]
pub async fn save_file(app: AppHandle, name: String, text: String) -> Result<bool, String> {
    ask(app, "save", json!({ "name": name, "text": text })).await.map(|v| v["value"] == "saved")
}

#[tauri::command]
pub async fn open_file(app: AppHandle) -> Result<Option<String>, String> {
    ask(app, "pick", json!({})).await.map(|v| v["text"].as_str().map(String::from))
}

/// The system bars around the page take its color.
#[tauri::command]
pub async fn bars(app: AppHandle, color: String, dark: bool) -> Result<(), String> {
    ask(app, "bars", json!({ "color": color, "dark": dark })).await.map(|_| ())
}

#[tauri::command]
pub fn set_window_icon(png: String) -> Result<(), String> {
    let _ = png;
    Ok(())
}

#[tauri::command]
pub fn install_info() -> Value {
    json!({ "method": "apk" })
}

/// FluidStore looks for its own update the way it does for the other Fluid apps.
#[tauri::command]
pub async fn update_check(engine: State<'_, Engine>, channel: String) -> Result<Value, String> {
    let _ = channel;
    let e: Arc<_> = engine.inner().clone();
    let now = env!("CARGO_PKG_VERSION");
    let r = tauri::async_runtime::spawn_blocking(move || {
        e.call("details", &json!({ "source": "fluid", "id": fluid::SELF.id }))
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(match r {
        Ok(v) => {
            let new = v["version"].as_str().unwrap_or("");
            // A release without a file for phones isn't an update here.
            let ok = v["file"].is_string() && fluidstore_core::version::newer(new, now);
            json!({ "available": ok, "current": now, "version": new, "method": "direct" })
        }
        Err(e) => json!({ "available": false, "current": now, "error": e.to_string(), "method": "direct" }),
    })
}

/// The signed list of hashes is checked first, and Android only takes a file with our certificate.
#[tauri::command]
pub async fn update_install(engine: State<'_, Engine>, channel: String) -> Result<(), String> {
    let _ = channel;
    let e: Arc<_> = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let a = json!({ "job": "self", "source": "fluid", "action": "update", "id": fluid::SELF.id, "name": "FluidStore" });
        e.job(&a, &mut |_| {}).map(|_| ()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Android itself refuses an update with another certificate, so compare that certificate.
#[tauri::command]
pub async fn self_verify(app: AppHandle) -> Value {
    let want = include_str!("../apk-cert-sha256.txt").trim();
    let id = app.config().identifier.clone();
    let l = ask(app, "list", json!({})).await.unwrap_or_default();
    let me = l["apps"].as_array().into_iter().flatten().find(|a| a["id"] == id.as_str());
    match me.and_then(|a| a["signer"].as_str()) {
        Some(s) if s.eq_ignore_ascii_case(want) => json!({ "status": "official", "detail": s }),
        Some(_) if cfg!(debug_assertions) => json!({ "status": "source" }),
        Some(s) => json!({ "status": "mismatch", "detail": s }),
        None => json!({ "status": "unknown" }),
    }
}
