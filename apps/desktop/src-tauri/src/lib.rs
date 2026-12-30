//! FluidStore's window. The screens (web/app) run in the system webview and reach the engine
//! (crates/core) through one command, `call`, plus `job` for changes that take a while.
//! Closing the window quits the app. For automatic updates the system starts it with --background
//! every few hours, which looks once without a window and ends.

#[cfg(not(target_os = "android"))]
mod icon;
#[cfg(target_os = "android")]
mod phone;
#[cfg(not(target_os = "android"))]
mod update;
#[cfg(target_os = "android")]
use phone as icon;
#[cfg(target_os = "android")]
use phone as update;

use fluidstore_core::app::App;
use serde_json::{json, Value};
#[cfg(not(target_os = "android"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

type Engine = Arc<App>;

/// Commands the window may use. `plan` and others stay out, so the list is the whole surface.
const ALLOWED: &[&str] = &[
    "about",
    "sources",
    "installed",
    "updates",
    "search",
    "browse",
    "pick",
    "details",
    "fluid",
    "web",
    "log",
    "log_add",
    "log_clear",
    "android",
    "android_close",
    "warm",
    "reach",
    "reach_all",
    "app_page",
    "repo_add",
    "repo_set",
    "repo_remove",
    "play_open",
    "may_install",
    "allow_install",
    "picture",
    "tools",
    "addons",
    "addons_list",
    "use",
    "github",
    "github_apps",
    "publish",
    "schedule",
    "snapshot",
    "feed",
    "browsers",
    "web_visit",
    "web_added",
    "remote_apps",
    "link",
    "plan",
    "open",
    "perms",
    "set_perm",
    "reset_perms",
    "remotes",
    "add_remote",
    "remove_remote",
    "hold",
    "catalog",
    "read_catalog",
    "stop",
    "load",
    "save",
];

#[tauri::command]
async fn call(engine: State<'_, Engine>, cmd: String, args: Value) -> Result<Value, String> {
    if !ALLOWED.contains(&cmd.as_str()) {
        return Err("not allowed".into());
    }
    let e = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || e.call(&cmd, &args).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Starts a change and returns at once. Progress and the result arrive as "job" events.
#[tauri::command]
fn job(app: AppHandle, engine: State<'_, Engine>, args: Value) {
    let e = engine.inner().clone();
    std::thread::spawn(move || {
        let id = args["job"].clone();
        let mut last = (None, String::new());
        let (mut out, mut sent) = (String::new(), std::time::Instant::now());
        let r = e.job(&args, &mut |p| {
            // Some tools print hundreds of lines a second, so they travel in bundles.
            out.push_str(&p.out);
            let step = if p.step.is_empty() { last.1.clone() } else { p.step };
            let news = (p.percent, &step) != (last.0, &last.1);
            if (news && sent.elapsed().as_millis() > 30) || sent.elapsed().as_millis() > 120 {
                let _ = app.emit(
                    "job",
                    json!({ "job": id, "state": "running", "percent": p.percent, "step": step, "out": std::mem::take(&mut out) }),
                );
                sent = std::time::Instant::now();
            }
            last = (p.percent, step);
        });
        if !out.is_empty() {
            let _ = app.emit(
                "job",
                json!({ "job": id, "state": "running", "percent": last.0, "step": last.1, "out": out }),
            );
        }
        let _ = app.emit(
            "job",
            match r {
                Ok(v) => json!({ "job": id, "state": "done", "result": v }),
                Err(e) => json!({ "job": id, "state": if e == fluidstore_core::source::Error::Stopped { "stopped" } else { "failed" }, "why": e.to_string() }),
            },
        );
    });
}

#[cfg(not(target_os = "android"))]
/// Folders that hold app icons on Linux. Nothing else on the disk can be shown.
fn icon_ok(p: &Path) -> bool {
    let Ok(p) = p.canonicalize() else { return false };
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut roots: Vec<PathBuf> =
        ["/usr/share", "/usr/local/share", "/var/lib/flatpak", "/var/lib/snapd", "/snap", "/opt"]
            .iter()
            .map(PathBuf::from)
            .collect();
    roots.extend(fluidstore_core::desktop::data_home());
    roots.extend(fluidstore_core::github::app_dir());
    ["png", "svg"].contains(&ext)
        && roots.iter().filter_map(|r| r.canonicalize().ok()).any(|r| p.starts_with(r))
}

/// A local app icon as a data address. An <img> never runs scripts inside an SVG.
#[cfg(not(target_os = "android"))]
#[tauri::command]
async fn app_icon(path: String) -> Result<String, String> {
    use base64::Engine as _;
    let p = PathBuf::from(&path);
    if !icon_ok(&p) || std::fs::metadata(&p).map_or(true, |m| m.len() > 2 << 20) {
        return Err("not an icon".into());
    }
    let b = std::fs::read(&p).map_err(|e| e.to_string())?;
    let kind = if path.ends_with(".svg") { "svg+xml" } else { "png" };
    Ok(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Only web links can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "android"))]
/// Saves text where the person chooses. False when they closed the window instead.
#[tauri::command]
async fn save_file(app: AppHandle, name: String, text: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let p = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_file_name(name).add_filter("JSON", &["json"]).blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(p) = p.and_then(|p| p.into_path().ok()) else { return Ok(false) };
    std::fs::write(p, text).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(not(target_os = "android"))]
/// Reads a file the person chooses. Nothing when they closed the window instead.
#[tauri::command]
async fn open_file(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let p = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().add_filter("JSON", &["json"]).blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(p) = p.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    if std::fs::metadata(&p).map_or(0, |m| m.len()) > 8 << 20 {
        return Err("That file is too big to be a setup or a catalog.".into());
    }
    std::fs::read_to_string(p).map(Some).map_err(|_| "That file isn't text.".into())
}

#[cfg(not(target_os = "android"))]
pub(crate) fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("FluidStore/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(12))
        .build()
        .unwrap_or_default()
}

#[cfg(not(target_os = "android"))]
/// Held while a window or a background look is working, so there is never more than one of them
/// changing things. The system lets go of it when the program ends, however it ends.
fn only_one(dir: &Path) -> Option<std::fs::File> {
    let _ = std::fs::create_dir_all(dir);
    let f = std::fs::File::create(dir.join("running.lock")).ok()?;
    f.try_lock().ok().map(|_| f)
}

#[cfg(not(target_os = "android"))]
/// The same folder Tauri gives the window.
fn data_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        fluidstore_core::desktop::data_home()
    };
    Some(base?.join("io.github.lin8x.fluidstore"))
}

#[cfg(not(target_os = "android"))]
/// What the timer starts: one look for updates, without a window.
fn background() {
    let Some(dir) = data_dir() else { return };
    // An open window looks for updates itself.
    let Some(_mine) = only_one(&dir) else { return };
    App::new(Some(dir.join("store.json"))).background();
}

#[cfg(target_os = "android")]
use phone::{app_icon, open_file, save_file};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(not(target_os = "android"))]
    if std::env::args().any(|a| a == "--background") {
        return background();
    }
    // Typed with a command, such as "fluidstore search notes", the app works in the terminal.
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).is_some_and(|a| {
        !a.contains(['/', ':']) && (!a.starts_with('-') || ["--help", "--version"].contains(&a.as_str()))
    }) {
        std::process::exit(fluidstore_cli::run(std::env::args().skip(1).collect()));
    }
    // WebKitGTK's faster drawing path leaves the window empty with some graphics drivers.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    let b = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(not(target_os = "android"))]
    let b = b.plugin(tauri_plugin_dialog::init()).plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(target_os = "android")]
    let b = b.plugin(fluidstore_phone::init());
    b.setup(|app| {
        let file = app.path().app_data_dir().ok().map(|d| d.join("store.json"));
        #[cfg(not(target_os = "android"))]
        {
            if let Some(f) = file.as_ref().and_then(|f| only_one(f.parent()?)) {
                app.manage(f);
            }
            app.manage::<Engine>(Arc::new(App::new(file)));
            update::finish_pending(app.handle());
            icon::start(app.handle());
        }
        #[cfg(target_os = "android")]
        app.manage::<Engine>(Arc::new(
            App::new(file).on(Box::new(fluidstore_phone::Android::new(app.handle()))),
        ));
        Ok(())
    })
    .invoke_handler(tauri::generate_handler![
        call,
        job,
        app_icon,
        open_url,
        save_file,
        open_file,
        #[cfg(target_os = "android")]
        phone::bars,
        icon::set_window_icon,
        update::install_info,
        update::update_check,
        update::update_install,
        update::self_verify
    ])
    .run(tauri::generate_context!())
    .expect("error while running FluidStore");
}

#[cfg(test)]
mod tests {
    /// A command the screens use but the window refuses would only show up as an empty page.
    #[test]
    fn the_screens_only_use_allowed_commands() {
        let js = concat!(
            include_str!("../../../../web/app/core.js"),
            include_str!("../../../../web/app/views.js"),
            include_str!("../../../../web/app/pages.js"),
            include_str!("../../../../web/app/themes.js"),
            include_str!("../../../../web/app/actions.js"),
            include_str!("../../../../web/app/publish.js"),
            include_str!("../../../../web/app/reach.js"),
            include_str!("../../../../web/app/webway.js")
        );
        let used: Vec<&str> = js.split("call(\"").skip(1).filter_map(|r| r.split('"').next()).collect();
        assert!(used.len() > 20);
        for c in used {
            assert!(super::ALLOWED.contains(&c), "{c}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_icons_can_be_read() {
        for p in ["/etc/passwd", "/usr/share/../../etc/passwd", "/usr/share/dict/words", "/nope.png"] {
            assert!(!super::icon_ok(std::path::Path::new(p)), "{p}");
        }
    }
}
