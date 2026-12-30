//! Android's side of FluidStore. Everything here ends up in `PhonePlugin.kt`.
#![cfg(target_os = "android")]
use fluidstore_core::phone::{Installed, Phone, Sites};
use fluidstore_core::source::Error;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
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

#[derive(Deserialize)]
struct Yes {
    value: bool,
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

impl<R: Runtime> Android<R> {
    /// Asks something that may take as long as the person likes, and takes it back on `stop`.
    fn wait<T: DeserializeOwned + Send + 'static>(
        &self,
        what: &'static str,
        with: Value,
        stop: &AtomicBool,
    ) -> Result<T, Error> {
        let (say, hear) = std::sync::mpsc::channel();
        let (me, w) = (Android(self.0.clone(), self.1), with.clone());
        std::thread::spawn(move || say.send(me.ask::<T>(what, w)));
        let mut told = false;
        loop {
            match hear.recv_timeout(Duration::from_millis(120)) {
                Ok(r) => return r,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return Err(Error::Failed("Android didn't answer.".into())),
            }
            if stop.load(Ordering::Relaxed) {
                if std::mem::replace(&mut told, true) {
                    return Err(Error::Stopped);
                }
                let _ = self.ask::<Value>("cancel", with.clone());
            }
        }
    }
}

impl<R: Runtime> Phone for Android<R> {
    fn allowed(&self) -> bool {
        self.ask::<Yes>("allowed", json!({})).is_ok_and(|v| v.value)
    }
    fn allow(&self) -> Result<bool, Error> {
        self.ask::<Yes>("allow", json!({})).map(|v| v.value)
    }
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
    fn install(&self, file: &Path, stop: &AtomicBool) -> Result<String, Error> {
        self.wait::<One>("install", json!({ "path": file }), stop).map(|v| v.value)
    }
    fn remove(&self, id: &str, stop: &AtomicBool) -> Result<(), Error> {
        self.wait::<Value>("remove", json!({ "id": id }), stop).map(|_| ())
    }
    fn open(&self, id: &str) -> Result<(), Error> {
        self.ask::<Value>("open", json!({ "id": id })).map(|_| ())
    }
    fn page(&self, id: &str) -> Result<(), Error> {
        self.ask::<Value>("page", json!({ "id": id })).map(|_| ())
    }
    fn sites(&self) -> Result<Sites, Error> {
        self.ask("sites", json!({}))
    }
    fn make(&self, url: &str, name: &str, icon: &str, browser: &str, stop: &AtomicBool) -> Result<(), Error> {
        let with = json!({ "url": url, "name": name, "icon": icon, "browser": browser });
        self.wait::<One>("make", with, stop).map(|_| ())
    }
    fn visit(&self, url: &str, browser: &str) -> Result<(), Error> {
        self.ask::<Value>("visit", json!({ "url": url, "browser": browser })).map(|_| ())
    }
    fn pin(&self, url: &str, name: &str, icon: &str, stop: &AtomicBool) -> Result<(), Error> {
        self.wait::<Value>("pin", json!({ "url": url, "name": name, "icon": icon }), stop).map(|_| ())
    }
    fn unpin(&self, url: &str) -> Result<bool, Error> {
        self.ask::<Yes>("unpin", json!({ "url": url })).map(|v| v.value)
    }
    fn site(&self, url: &str, name: &str) -> Result<(), Error> {
        self.ask::<Value>("site", json!({ "url": url, "name": name })).map(|_| ())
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
