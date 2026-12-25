//! The Fluid apps: where they live, whether they are on this computer, and how to open them.
use crate::assets::Asset;
use crate::source::{Error, Package, Plan};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub repo: &'static str,
}

#[rustfmt::skip]
pub const APPS: &[App] = &[
    App { id: "fluidmusic", name: "FluidMusic", summary: "Your music, on your terms", repo: "FluidMusic" },
    App { id: "fluidnettest", name: "FluidNettest", summary: "Network and security toolkit", repo: "FluidNettest" },
    App { id: "fluidbudgeting", name: "FluidBudgeting", summary: "Take your money back", repo: "FluidBudgeting" },
    App { id: "fluidmessages", name: "FluidMessages", summary: "Texts and chats in one inbox", repo: "FluidMessages" },
    App { id: "fluidlibrary", name: "FluidLibrary", summary: "Your books, your shelf", repo: "FluidLibrary" },
    App { id: "fluidgallery", name: "FluidGallery", summary: "A private photo library", repo: "FluidGallery" },
    App { id: "fluidfiles", name: "FluidFiles", summary: "Files, moved and backed up", repo: "FluidFiles" },
    App { id: "fluidlink", name: "FluidLink", summary: "Your phone and computers, as one", repo: "FluidLink" },
    App { id: "fluidcamera", name: "FluidCamera", summary: "A private, fast camera", repo: "FluidCamera" },
    App { id: "fluidtv", name: "FluidTV Launcher", summary: "A TV home screen without ads", repo: "FluidTV-Launcher" },
    App { id: "openpacketlab", name: "OpenPacketLab", summary: "Build networks, watch packets", repo: "OpenPacketLab" },
    App { id: "opendirectory", name: "OpenDirectory", summary: "Every computer you manage", repo: "OpenDirectory" },
    App { id: "fashionablyquick", name: "FashionablyQuick", summary: "Outfits, sorted", repo: "FashionablyQuick" },
];

pub fn latest(app: &App) -> Plan {
    let url = format!("https://api.github.com/repos/Lin8x/{}/releases/latest", app.repo);
    Plan::new(
        "curl",
        &[
            "-fsSL",
            "--proto",
            "=https",
            "--max-time",
            "20",
            "-H",
            "Accept: application/vnd.github+json",
            &url,
        ],
    )
}

pub struct Release {
    pub version: String,
    pub files: Vec<Asset>,
}

pub fn read_release(out: &str) -> Result<Release, Error> {
    let v: serde_json::Value = serde_json::from_str(out).map_err(|e| Error::Unreadable(e.to_string()))?;
    let tag = v["tag_name"].as_str().ok_or_else(|| Error::Unreadable("the release has no version".into()))?;
    let files = v["assets"].as_array().into_iter().flatten();
    let files = files.filter_map(|a| {
        Some(Asset {
            name: a["name"].as_str()?.into(),
            url: a["browser_download_url"].as_str()?.into(),
            size: a["size"].as_u64().unwrap_or(0),
        })
    });
    Ok(Release { version: tag.trim_start_matches('v').into(), files: files.collect() })
}

/// A launcher entry of one of the Fluid apps.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub app: &'static str,
    pub version: String,
    pub exec: Vec<String>,
}

impl Entry {
    /// How big the AppImage behind this entry is, if it is one.
    pub fn appimage_size(&self) -> Option<u64> {
        let f = self.exec.iter().find(|w| w.to_lowercase().ends_with(".appimage"))?;
        std::fs::metadata(f).ok().map(|m| m.len())
    }
}

/// Reads a .desktop file. Only the main section counts, not its extra actions.
pub fn read_entry(text: &str) -> Option<Entry> {
    let main = text
        .lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['));
    let (mut name, mut exec, mut version) = ("", "", "");
    for l in main {
        match l.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("Name", v)) => name = v,
            Some(("Exec", v)) => exec = v,
            Some(("X-AppImage-Version", v)) => version = v,
            _ => {}
        }
    }
    // Some apps call their desktop version "FluidMessages Web" or "OpenDirectory Admin Center".
    let app = APPS
        .iter()
        .find(|a| name == a.name || name.strip_prefix(a.name).is_some_and(|r| r.starts_with(' ')))?;
    let exec = words(exec);
    (!exec.is_empty()).then(|| Entry { app: app.id, version: version.trim_start_matches('v').into(), exec })
}

/// Splits an Exec line by the desktop entry rules and drops field codes such as %U.
fn words(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (vec![], String::new(), false, false);
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => cur.extend(it.next()),
            ' ' if !quoted => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            '%' => {
                if it.next() == Some('%') {
                    cur.push('%');
                }
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Where launcher entries live, the person's own first, so those win over the system's.
pub fn entry_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data =
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.map(|h| h.join(".local/share")));
    let sys = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    data.into_iter().chain(sys.split(':').map(PathBuf::from)).map(|d| d.join("applications")).collect()
}

pub fn entries(dirs: &[impl AsRef<Path>]) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for d in dirs {
        let Ok(files) = std::fs::read_dir(d) else { continue };
        let mut files: Vec<PathBuf> = files
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
            .collect();
        files.sort();
        for e in files.iter().filter_map(|p| read_entry(&std::fs::read_to_string(p).ok()?)) {
            if !out.iter().any(|o| o.app == e.app) {
                out.push(e);
            }
        }
    }
    out
}

pub fn package(app: &App, version: &str, new_version: &str) -> Package {
    Package {
        source: "fluid".into(),
        id: app.id.into(),
        name: app.name.into(),
        summary: app.summary.into(),
        version: version.into(),
        new_version: new_version.into(),
        origin: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_launcher_entries() {
        let t = "[Desktop Entry]\nName=FluidCamera\nExec=env DESKTOPINTEGRATION=1 \"/home/sam/My Apps/fluidcamera.appimage\" %U\nX-AppImage-Version=v0.7.0\n[Desktop Action photo]\nName=Take a photo\nExec=/wrong --photo\n";
        let e = read_entry(t).unwrap();
        assert_eq!((e.app, e.version.as_str()), ("fluidcamera", "0.7.0"));
        assert_eq!(e.exec, ["env", "DESKTOPINTEGRATION=1", "/home/sam/My Apps/fluidcamera.appimage"]);
        assert_eq!(
            read_entry("[Desktop Entry]\nName=FluidMessages Web\nExec=/a\n").unwrap().app,
            "fluidmessages"
        );
        assert!(read_entry("[Desktop Entry]\nName=FluidMusical\nExec=/a\n").is_none());
        assert!(read_entry("[Desktop Entry]\nName=FluidMusic\nExec=\n").is_none());
    }

    #[test]
    fn reads_releases() {
        let r = read_release(r#"{"tag_name":"v1.2.0","assets":[{"name":"A.apk","browser_download_url":"https://example.org/A.apk","size":9}]}"#).unwrap();
        assert_eq!((r.version.as_str(), r.files.len(), r.files[0].size), ("1.2.0", 1, 9));
        assert!(read_release(r#"{"message":"Not Found"}"#).is_err());
    }
}
