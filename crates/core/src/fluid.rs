//! The Fluid apps: where they live, whether they are on this device, and how to open them.
use crate::desktop::{self, Entry, Menu};
use crate::github;
use crate::source::{Error, Package};
use serde::Serialize;
use serde_json::Value;
use std::sync::RwLock;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub repo: &'static str,
    /// The app's official release key. FluidMessages publishes its list of hashes without a signature.
    #[serde(skip)]
    pub key: Option<&'static str>,
}

#[rustfmt::skip]
pub const APPS: &[App] = &[
    App { id: "fluidmusic", name: "FluidMusic", summary: "Your music, on your terms", repo: "Lin8x/FluidMusic", key: Some(include_str!("../keys/FluidMusic.asc")) },
    App { id: "fluidnettest", name: "FluidNettest", summary: "Network and security toolkit", repo: "Lin8x/FluidNettest", key: Some(include_str!("../keys/FluidNettest.asc")) },
    App { id: "fluidbudgeting", name: "FluidBudgeting", summary: "Take your money back", repo: "Lin8x/FluidBudgeting", key: Some(include_str!("../keys/FluidBudgeting.asc")) },
    App { id: "fluidmessages", name: "FluidMessages", summary: "Texts and chats in one inbox", repo: "Lin8x/FluidMessages", key: None },
    App { id: "fluidlibrary", name: "FluidLibrary", summary: "Your books, your shelf", repo: "Lin8x/FluidLibrary", key: Some(include_str!("../keys/FluidLibrary.asc")) },
    App { id: "fluidgallery", name: "FluidGallery", summary: "A private photo library", repo: "Lin8x/FluidGallery", key: Some(include_str!("../keys/FluidGallery.asc")) },
    App { id: "fluidfiles", name: "FluidFiles", summary: "Files, moved and backed up", repo: "Lin8x/FluidFiles", key: Some(include_str!("../keys/FluidFiles.asc")) },
    App { id: "fluidlink", name: "FluidLink", summary: "Your phone and computers, as one", repo: "Lin8x/FluidLink", key: Some(include_str!("../keys/FluidLink.asc")) },
    App { id: "fluidcamera", name: "FluidCamera", summary: "A private, fast camera", repo: "Lin8x/FluidCamera", key: Some(include_str!("../keys/FluidCamera.asc")) },
    App { id: "fluidtv", name: "FluidTV Launcher", summary: "A TV home screen without ads", repo: "Lin8x/FluidTV-Launcher", key: Some(include_str!("../keys/FluidTV-Launcher.asc")) },
    App { id: "fluidlauncher", name: "FluidLauncher", summary: "A home screen that is all yours", repo: "Lin8x/FluidLauncher", key: Some(include_str!("../keys/FluidLauncher.asc")) },
    App { id: "openpacketlab", name: "OpenPacketLab", summary: "Build networks, watch packets", repo: "Lin8x/OpenPacketLab", key: Some(include_str!("../keys/OpenPacketLab.asc")) },
    App { id: "opendirectory", name: "OpenDirectory", summary: "Every computer you manage", repo: "Lin8x/OpenDirectory", key: Some(include_str!("../keys/OpenDirectory.asc")) },
    App { id: "fashionablyquick", name: "FashionablyQuick", summary: "Outfits, sorted", repo: "Lin8x/FashionablyQuick", key: Some(include_str!("../keys/FashionablyQuick.asc")) },
];

/// FluidStore itself. It isn't in the list, but updates the same way on Android.
pub const SELF: App = App {
    id: "fluidstore",
    name: "FluidStore",
    summary: "Every app, one store",
    repo: "Lin8x/FluidStore",
    key: Some(include_str!("../keys/FluidStore.asc")),
};

/// Whose apps these are, on GitHub.
pub const MAKER: &str = "Lin8x";

pub fn built_in(repo: &str) -> bool {
    APPS.iter().chain([&SELF]).any(|a| a.repo.eq_ignore_ascii_case(repo))
}

/// Apps that came out after this FluidStore, and what Android calls each. `hub::own` finds them. They have no
/// key in here, so they are checked like FluidMessages: against the project's list or GitHub's own hash.
static LATER: RwLock<Vec<(&'static App, &'static str)>> = RwLock::new(vec![]);

/// Takes in what `hub::own` found. The list lives as long as FluidStore runs, so nothing is made twice.
pub fn learn(l: &Value) {
    let mut have = LATER.write().unwrap_or_else(|e| e.into_inner());
    let keep = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
    let mut new = vec![];
    for x in l.as_array().into_iter().flatten().filter(|x| x["app"] == true) {
        let t = |k: &str| x[k].as_str().unwrap_or("");
        let id: String =
            t("name").chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
        let taken = APPS.iter().any(|a| a.id == id)
            || id == SELF.id
            || new.iter().any(|n: &(&App, &str)| n.0.id == id);
        if id.is_empty() || taken || github::repo(t("repo")).is_none() {
            continue;
        }
        let guess = format!("io.github.lin8x.{id}");
        let pkg = if t("pkg").is_empty() { &guess } else { t("pkg") };
        let about = if t("about").is_empty() { "By Lin8x" } else { t("about") };
        let old = have.iter().find(|h| h.0.repo == t("repo") && h.0.summary == about);
        let app = old.map_or_else(
            || {
                &*Box::leak(Box::new(App {
                    id: keep(&id),
                    name: keep(t("name")),
                    summary: keep(about),
                    repo: keep(t("repo")),
                    key: None,
                }))
            },
            |h| h.0,
        );
        new.push((app, old.filter(|h| h.1 == pkg).map_or_else(|| keep(pkg), |h| h.1)));
    }
    *have = new;
}

fn later() -> Vec<(&'static App, &'static str)> {
    LATER.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What Android calls an app that came out later.
pub fn later_package(id: &str) -> Option<&'static str> {
    later().into_iter().find(|x| x.0.id == id).map(|x| x.1)
}

/// The built-in list and what came out since.
pub fn all() -> Vec<&'static App> {
    APPS.iter().chain(later().into_iter().map(|x| x.0)).collect()
}

pub fn get(id: &str) -> Option<&'static App> {
    if id == SELF.id {
        return Some(&SELF);
    }
    all().into_iter().find(|a| a.id == id)
}

/// Some apps call their desktop version "FluidMessages Web" or "OpenDirectory Admin Center".
fn is(app: &App, name: &str) -> bool {
    name == app.name || name.strip_prefix(app.name).is_some_and(|r| r.starts_with(' '))
}

/// A copy of a Fluid app on this device.
#[derive(Debug, Clone, Default)]
pub struct Here {
    pub version: String,
    pub entry: Option<Entry>,
    /// Windows: the command its own uninstaller uses.
    pub uninstall: String,
}

impl Here {
    /// How big the AppImage behind it is, if it is one.
    pub fn size(&self) -> Option<u64> {
        std::fs::metadata(github::appimage(self.entry.as_ref()?)?).ok().map(|m| m.len())
    }
}

pub fn here(app: &App, menu: &Menu) -> Option<Here> {
    if cfg!(windows) {
        return installed_windows().into_iter().find(|w| is(app, &w.0)).map(|(_, version, uninstall)| Here {
            version,
            entry: None,
            uninstall,
        });
    }
    let mine: Vec<&Entry> = menu.entries.iter().filter(|e| !e.hidden && is(app, &e.name)).collect();
    // An entry whose AppImage is gone is only a leftover.
    let e = mine.into_iter().find(|e| github::appimage(e).is_none_or(|p| p.is_file()))?;
    Some(Here { version: e.version.clone(), entry: Some(e.clone()), uninstall: String::new() })
}

/// Name, version and uninstall command of everything in Windows' own list.
pub fn installed_windows() -> Vec<(String, String, String)> {
    #[cfg(windows)]
    {
        use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
        const K: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
        const K32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
        let mut out = vec![];
        for (root, path) in [(CURRENT_USER, K), (LOCAL_MACHINE, K), (LOCAL_MACHINE, K32)] {
            let Ok(k) = root.open(path) else { continue };
            for n in k.keys().into_iter().flatten() {
                if let Ok(a) = k.open(&n) {
                    if let Ok(name) = a.get_string("DisplayName") {
                        out.push((
                            name,
                            a.get_string("DisplayVersion").unwrap_or_default(),
                            a.get_string("UninstallString").unwrap_or_default(),
                        ));
                    }
                }
            }
        }
        out
    }
    #[cfg(not(windows))]
    vec![]
}

/// Opens a Windows app by its Start menu shortcut.
pub fn open_windows(name: &str) -> Result<(), Error> {
    let dirs = [
        ("APPDATA", "Microsoft\\Windows\\Start Menu\\Programs"),
        ("PROGRAMDATA", "Microsoft\\Windows\\Start Menu\\Programs"),
    ];
    let mut todo: Vec<std::path::PathBuf> = dirs
        .iter()
        .filter_map(|(v, p)| Some(std::path::PathBuf::from(std::env::var_os(v)?).join(p)))
        .collect();
    let (want, mut best) = (name.to_lowercase(), None::<(usize, std::path::PathBuf)>);
    while let Some(d) = todo.pop() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()) {
            if f.is_dir() {
                todo.push(f);
            } else if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                let n = f.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
                // "Pigment 4.2 (x64)" in the list is "Pigment" in the menu.
                if (n == want || want.starts_with(&format!("{n} ")) || n.starts_with(&format!("{want} ")))
                    && !n.contains("uninstall")
                    && best.as_ref().is_none_or(|b| n.len().abs_diff(want.len()) < b.0)
                {
                    best = Some((n.len().abs_diff(want.len()), f));
                }
            }
        }
    }
    let (_, f) = best.ok_or_else(|| Error::Failed(format!("{name} has no Start menu shortcut to open.")))?;
    desktop::start(&["explorer.exe".into(), f.to_string_lossy().into()])
}

pub fn package(app: &App, version: &str, new_version: &str) -> Package {
    Package {
        source: "fluid".into(),
        id: app.id.into(),
        name: app.name.into(),
        summary: app.summary.into(),
        version: version.into(),
        new_version: new_version.into(),
        what: "app".into(),
        opens: true,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_its_own_names() {
        let a = |id| get(id).unwrap();
        assert!(is(a("fluidmusic"), "FluidMusic") && is(a("fluidmessages"), "FluidMessages Web"));
        assert!(!is(a("fluidmusic"), "FluidMusical"));
    }

    #[test]
    fn takes_in_apps_that_came_out_later() {
        let app = |n: &str, app: bool| serde_json::json!({ "repo": format!("Lin8x/{n}"), "name": n, "about": "", "app": app });
        learn(&serde_json::json!([app("Fluid-Later", true), app("website", false), app("FluidMusic", true)]));
        let l = get("fluidlater").unwrap();
        assert_eq!((l.name, l.summary, l.key), ("Fluid-Later", "By Lin8x", None));
        assert_eq!(crate::phone::fluid("fluidlater"), Some("io.github.lin8x.fluidlater"));
        assert!(get("website").is_none() && get("fluidmusic").unwrap().key.is_some());
        learn(&Value::Null);
        assert!(get("fluidlater").is_none());
    }
}
