//! The Fluid apps: where they live, whether they are on this device, and how to open them.
use crate::desktop::{self, Entry, Menu};
use crate::github;
use crate::source::{Error, Package};
use serde::Serialize;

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

pub fn get(id: &str) -> Option<&'static App> {
    if id == SELF.id {
        return Some(&SELF);
    }
    APPS.iter().find(|a| a.id == id)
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
}
