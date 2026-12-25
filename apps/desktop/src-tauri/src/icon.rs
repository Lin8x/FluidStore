//! The icon color people pick in Settings, Appearance. It changes the window and taskbar icon
//! right away and again at every start. The icon in the app menu belongs to the installer.
use base64::Engine;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

fn file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("window-icon.png"))
}

fn show(app: &AppHandle, png: &[u8]) -> Result<(), String> {
    let img = tauri::image::Image::from_bytes(png).map_err(|e| e.to_string())?;
    for w in app.webview_windows().values() {
        w.set_icon(img.clone()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn start(app: &AppHandle) {
    if let Some(b) = file(app).and_then(|f| std::fs::read(f).ok()) {
        let _ = show(app, &b);
    }
}

/// `png` is base64. Empty text puts the normal icon back at the next start.
#[tauri::command]
pub fn set_window_icon(app: AppHandle, png: String) -> Result<(), String> {
    let f = file(&app).ok_or("no data folder")?;
    if png.is_empty() {
        let _ = std::fs::remove_file(f);
        if let Some(i) = app.default_window_icon() {
            for w in app.webview_windows().values() {
                w.set_icon(i.clone()).map_err(|e| e.to_string())?;
            }
        }
        return Ok(());
    }
    if png.len() > 2 << 20 {
        return Err("too big".into());
    }
    let b = base64::engine::general_purpose::STANDARD.decode(png).map_err(|_| "not a picture")?;
    show(&app, &b)?;
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(f, b).map_err(|e| e.to_string())
}
