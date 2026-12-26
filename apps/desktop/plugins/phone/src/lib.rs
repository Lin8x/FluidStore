//! Android's side of FluidStore. Everything here ends up in `PhonePlugin.kt`.
#![cfg(target_os = "android")]
use fluidstore_core::phone::{Installed, Phone};
use fluidstore_core::source::Error;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, Runtime};

pub struct Handle<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Handle<R> {
    /// Waits for Android's answer, so never call it on the main thread.
    pub fn ask<T: DeserializeOwned>(&self, what: &str, with: Value) -> Result<T, String> {
        self.0.run_mobile_plugin(what, with).map_err(|e| match e {
            tauri::plugin::mobile::PluginInvokeError::InvokeRejected(r) => {
                r.message.unwrap_or_else(|| "Android said no.".into())
            }
            e => e.to_string(),
        })
    }
}

#[derive(Deserialize)]
struct One {
    value: String,
}

pub struct Android<R: Runtime>(pub tauri::AppHandle<R>, pub u32);

impl<R: Runtime> Android<R> {
    pub fn new(app: &tauri::AppHandle<R>) -> Self {
        // Every Android can say its version this way, before the window exists.
        let sdk = std::process::Command::new("getprop")
            .arg("ro.build.version.sdk")
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
            .unwrap_or(33);
        Android(app.clone(), sdk)
    }
    fn ask<T: DeserializeOwned>(&self, what: &str, with: Value) -> Result<T, Error> {
        self.0.state::<Handle<R>>().ask(what, with).map_err(|e| {
            if e == "stopped" {
                Error::Stopped
            } else {
                Error::Failed(e)
            }
        })
    }
}

impl<R: Runtime> Phone for Android<R> {
    fn sdk(&self) -> u32 {
        self.1
    }
    fn list(&self) -> Result<Vec<Installed>, Error> {
        #[derive(Deserialize)]
        struct List {
            apps: Vec<Installed>,
        }
        self.ask::<List>("list", json!({})).map(|l| l.apps)
    }
    fn install(&self, file: &Path) -> Result<String, Error> {
        self.ask::<One>("install", json!({ "path": file })).map(|v| v.value)
    }
    fn remove(&self, id: &str) -> Result<(), Error> {
        self.ask::<Value>("remove", json!({ "id": id })).map(|_| ())
    }
    fn open(&self, id: &str) -> Result<(), Error> {
        self.ask::<Value>("open", json!({ "id": id })).map(|_| ())
    }
    fn view(&self, url: &str) -> Result<(), Error> {
        self.ask::<Value>("view", json!({ "url": url })).map(|_| ())
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("fluidstore-phone")
        .setup(|app, api| {
            app.manage(Handle::<R>(
                api.register_android_plugin("io.github.lin8x.fluidstore.phone", "PhonePlugin")?,
            ));
            Ok(())
        })
        .build()
}
