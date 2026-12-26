//! Add-ons for the desktop in use: the KDE Store on Plasma, and extensions.gnome.org on GNOME.
//! They go into the person's own folders, so none of this needs an administrator.
use crate::catalog::plain;
use crate::desktop;
use crate::log;
use crate::run::{Progress, Runner, Tell};
use crate::source::{check_id, Error, Package, Plan};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const KDE: &str = "https://api.kde-look.org/ocs/v1/content/data";
const GNOME: &str = "https://extensions.gnome.org";
const SOON: Duration = Duration::from_secs(20);

/// How a kind of add-on is recognized inside its download, and the folder it belongs in.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// A folder with metadata.json or metadata.desktop, named after the id in there.
    Pack,
    /// Folders that hold this file or folder.
    Folder(&'static [&'static str]),
    /// Single files with one of these endings.
    Files(&'static [&'static str]),
    /// Pictures, or a folder with pictures in it.
    Pictures,
}
struct Kind {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    look: &'static str,
    /// KDE Store categories for Plasma 6 and Plasma 5.
    six: &'static str,
    five: &'static str,
    to: &'static str,
    shape: Shape,
}
use Shape::*;

#[rustfmt::skip]
const KINDS: &[Kind] = &[
    Kind { id: "global", name: "Global themes", about: "Change the whole desktop at once", look: "palette purple", six: "722", five: "121", to: "plasma/look-and-feel", shape: Pack },
    Kind { id: "colors", name: "Colors", about: "Color schemes for windows and buttons", look: "brush orange", six: "112", five: "112", to: "color-schemes", shape: Files(&["colors"]) },
    Kind { id: "wallpapers", name: "Wallpapers", about: "Pictures for the desktop", look: "image sky", six: "299x300x297x298", five: "299x300x297x298", to: "wallpapers", shape: Pictures },
    Kind { id: "icons", name: "Icons", about: "A new look for every app icon", look: "layout-grid blue", six: "132", five: "132", to: "icons", shape: Folder(&["index.theme"]) },
    Kind { id: "cursors", name: "Cursors", about: "Mouse pointers", look: "mouse-pointer-2 ink", six: "107", five: "107", to: "icons", shape: Folder(&["cursors"]) },
    Kind { id: "widgets", name: "Widgets", about: "Clocks, weather, menus and more", look: "puzzle green", six: "705x706x707x708x709x710x711x712", five: "105x463x399x398x425x420x424", to: "plasma/plasmoids", shape: Pack },
    Kind { id: "style", name: "Plasma styles", about: "Panels, menus and pop-ups", look: "layers indigo", six: "104", five: "104", to: "plasma/desktoptheme", shape: Folder(&["metadata.json", "metadata.desktop", "colors"]) },
    Kind { id: "windows", name: "Window frames", about: "Title bars and their buttons", look: "app-window teal", six: "114x717", five: "114", to: "aurorae/themes", shape: Folder(&["decoration.svg", "decoration.svgz"]) },
    Kind { id: "splash", name: "Splash screens", about: "What you see while signing in", look: "sparkles pink", six: "716", five: "488", to: "plasma/look-and-feel", shape: Pack },
    Kind { id: "scripts", name: "Window scripts", about: "Tiling, snapping and other window tricks", look: "code ink", six: "720", five: "210", to: "kwin/scripts", shape: Pack },
    Kind { id: "effects", name: "Window effects", about: "How windows open, close and move", look: "zap gold", six: "719", five: "209", to: "kwin/effects", shape: Pack },
    Kind { id: "switch", name: "Window switchers", about: "What Alt+Tab looks like", look: "copy brown", six: "721", five: "211", to: "kwin/tabbox", shape: Pack },
];

/// "kde", "gnome" or nothing: which desktop's add-ons fit here.
pub fn desktop(r: &dyn Runner) -> &'static str {
    let d = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase();
    let is = |n: &str| d.split(':').any(|x| x == n);
    if !cfg!(target_os = "linux") {
        ""
    } else if is("KDE") {
        "kde"
    } else if is("GNOME") && r.has("gnome-extensions") {
        "gnome"
    } else {
        ""
    }
}

fn six(r: &dyn Runner) -> bool {
    r.has("kpackagetool6") || !r.has("kpackagetool5")
}

/// What there is to browse on this desktop.
pub fn state(r: &dyn Runner) -> Value {
    match desktop(r) {
        "kde" => {
            json!({ "desktop": "kde", "name": "KDE Plasma", "groups": KINDS.iter().map(|k| json!({ "id": k.id, "name": k.name, "about": k.about, "look": k.look })).collect::<Vec<_>>() })
        }
        "gnome" => {
            json!({ "desktop": "gnome", "name": "GNOME", "groups": [{ "id": "extensions", "name": "Extensions", "about": "Small additions to the GNOME desktop", "look": "puzzle green" }] })
        }
        _ => json!({ "desktop": "", "name": "", "groups": [] }),
    }
}

fn kind(id: &str) -> Result<&'static Kind, Error> {
    KINDS.iter().find(|k| k.id == id).ok_or(Error::Unsupported)
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn json(t: &str) -> Result<Value, Error> {
    serde_json::from_str(t).map_err(|e| Error::Unreadable(e.to_string()))
}

/// Letters and digits as they are, everything else as %XX.
fn encoded(q: &str) -> String {
    q.bytes()
        .take(120)
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// One page of add-ons: popular, new or a search.
pub fn browse(r: &dyn Runner, group: &str, sort: &str, words: &str, page: u32) -> Result<Vec<Value>, Error> {
    let q = encoded(words.trim());
    match desktop(r) {
        "kde" => {
            let six = six(r);
            let cats = match group {
                "" => KINDS
                    .iter()
                    .filter(|k| k.id != "wallpapers")
                    .map(|k| if six { k.six } else { k.five })
                    .collect::<Vec<_>>()
                    .join("x"),
                g => kind(g).map(|k| if six { k.six } else { k.five })?.to_string(),
            };
            let sort = match sort {
                "new" => "new",
                "name" => "alpha",
                "best" => "high",
                _ => "down",
            };
            let v = json(&r.fetch(
                &format!(
                    "{KDE}?categories={cats}&sortmode={sort}&search={q}&page={}&pagesize=30&format=json",
                    page.max(1) - 1
                ),
                None,
            )?)?;
            Ok(v["data"].as_array().into_iter().flatten().filter_map(|x| kde_card(x, six)).collect())
        }
        "gnome" => {
            let sort = match sort {
                "new" => "recent",
                "name" => "name",
                _ => "popularity",
            };
            let v = json(&r.fetch(
                &format!(
                    "{GNOME}/extension-query/?sort={sort}&page={}&n_per_page=30&shell_version={}&search={q}",
                    page.max(1),
                    shell(r)
                ),
                None,
            )?)?;
            Ok(v["extensions"].as_array().into_iter().flatten().filter_map(gnome_card).collect())
        }
        _ => Ok(vec![]),
    }
}

/// Which of our kinds a KDE Store entry is.
fn kind_of(v: &Value, six: bool) -> Option<&'static Kind> {
    let t = v["typeid"].as_u64().map(|n| n.to_string()).unwrap_or_else(|| s(v, "typeid").to_string());
    KINDS.iter().find(|k| (if six { k.six } else { k.five }).split('x').any(|c| c == t))
}

fn number(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0)
}

fn kde_card(x: &Value, six: bool) -> Option<Value> {
    let k = kind_of(x, six)?;
    let id = number(&x["id"]);
    if id == 0 || files(x).is_empty() {
        return None;
    }
    let mut v = json!(Package {
        source: "kde".into(),
        id: id.to_string(),
        name: plain(s(x, "name")).chars().take(80).collect(),
        summary: Some(plain(s(x, "summary"))).filter(|t| !t.is_empty()).unwrap_or_else(|| k.name.into()),
        version: version(x),
        what: "addon".into(),
        icon: picture(s(x, "previewpic1")).into(),
        ..Default::default()
    });
    v["group"] = json!(k.id);
    v["kind"] = json!(k.name);
    v["dev"] = x["personid"].clone();
    v["downloads"] = json!(number(&x["downloads"]));
    v["score"] = json!(number(&x["score"]));
    v["files"] = json!(files(x).len());
    Some(v)
}

/// Not every maker writes a version, so the day of the last change stands in for it.
fn version(x: &Value) -> String {
    let v = s(x, "version").trim().trim_start_matches('v');
    if v.is_empty() || v.len() > 24 {
        s(x, "changed").chars().take(10).collect()
    } else {
        v.into()
    }
}

/// Only pictures from the stores themselves are shown.
fn picture(u: &str) -> &str {
    if u.starts_with("https://images.pling.com/") {
        u
    } else {
        ""
    }
}

const ENDS: &[&str] = &[
    ".tar.gz",
    ".tgz",
    ".tar.xz",
    ".txz",
    ".tar.bz2",
    ".tar.zst",
    ".tar",
    ".zip",
    ".plasmoid",
    ".kwinscript",
    ".kwineffect",
    ".colors",
    ".png",
    ".jpg",
    ".jpeg",
    ".webp",
];

/// The downloads of a KDE Store entry that FluidStore can unpack: name, address, size.
fn files(x: &Value) -> Vec<(String, String, u64)> {
    let l = (1..=60).map_while(|i| {
        let n = s(x, &format!("downloadname{i}"));
        x.get(format!("downloadlink{i}")).map(|u| {
            (
                n.to_string(),
                u.as_str().unwrap_or("").to_string(),
                number(&x[format!("downloadsize{i}")]) * 1024,
            )
        })
    });
    l.filter(|(n, u, _)| {
        let n = n.to_lowercase();
        let host = crate::web::host(u);
        u.starts_with("https://")
            && ["pling.com", "opendesktop.org", "kde.org"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
            && ENDS.iter().any(|e| n.ends_with(e))
            // Packages for one distribution, not themes.
            && !n.contains(".pkg.tar")
    })
    .collect()
}

fn gnome_card(x: &Value) -> Option<Value> {
    let id = check_id(s(x, "uuid")).ok()?;
    let icon = s(x, "icon");
    let mut v = json!(Package {
        source: "gnome".into(),
        id: id.into(),
        name: s(x, "name").into(),
        summary: s(x, "description").lines().next().unwrap_or("").chars().take(160).collect(),
        what: "addon".into(),
        icon: if icon.starts_with("/extension-data/") { format!("{GNOME}{icon}") } else { String::new() },
        ..Default::default()
    });
    v["group"] = json!("extensions");
    v["kind"] = json!("Extension");
    v["dev"] = x["creator"].clone();
    v["downloads"] = json!(number(&x["downloads"]));
    Some(v)
}

/// "49" from "GNOME Shell 49.1".
fn shell(r: &dyn Runner) -> String {
    let o = r.read(&Plan::new("gnome-shell", &["--version"]), SOON).unwrap_or_default();
    let v = o.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit())).unwrap_or("");
    v.split('.').next().unwrap_or("").into()
}

fn entry(r: &dyn Runner, id: &str) -> Result<Value, Error> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::BadId(id.into()));
    }
    let v = json(&r.fetch(&format!("{KDE}/{id}?format=json"), None)?)?;
    v["data"][0]
        .is_object()
        .then(|| v["data"][0].clone())
        .ok_or_else(|| Error::Failed("The KDE Store doesn't have this any more.".into()))
}

pub fn details(r: &dyn Runner, source: &str, id: &str) -> Result<Value, Error> {
    if source == "gnome" {
        let x = json(&r.fetch(&format!("{GNOME}/extension-info/?uuid={}", encoded(check_id(id)?)), None)?)?;
        let shot = s(&x, "screenshot");
        return Ok(
            json!({ "text": s(&x, "description"), "dev": x["creator"], "home": format!("{GNOME}{}", s(&x, "link")), "code": if s(&x, "url").starts_with("https://") { s(&x, "url") } else { "" }, "version": newest(&x, &shell(r)).to_string(), "shots": if shot.starts_with("/extension-data/") { json!([{ "url": format!("{GNOME}{shot}") }]) } else { json!([]) } }),
        );
    }
    let x = entry(r, id)?;
    let shots: Vec<Value> = (1..=8)
        .map(|i| picture(s(&x, &format!("previewpic{i}"))))
        .filter(|u| !u.is_empty())
        .map(|u| json!({ "url": u }))
        .collect();
    Ok(json!({
        "text": plain(s(&x, "description")), "dev": x["personid"], "version": version(&x), "shots": shots, "home": format!("https://store.kde.org/p/{id}"),
        "releases": [{ "version": version(&x), "text": plain(s(&x, "changelog")) }], "changed": s(&x, "changed").chars().take(10).collect::<String>(),
        "files": files(&x).into_iter().map(|(n, _, z)| json!({ "name": n, "size": z })).collect::<Vec<_>>(),
        "kind": kind_of(&x, six(r)).map(|k| k.name), "downloads": number(&x["downloads"]),
    }))
}

/// The newest version number an extension has for this GNOME.
fn newest(x: &Value, shell: &str) -> u64 {
    let m = x["shell_version_map"].as_object();
    m.into_iter()
        .flatten()
        .filter(|(k, _)| k.split('.').next() == Some(shell))
        .map(|(_, v)| number(&v["version"]))
        .max()
        .unwrap_or(0)
}

// ---- on this computer ----

fn gnome_dir() -> Option<PathBuf> {
    Some(desktop::data_home()?.join("gnome-shell/extensions"))
}

/// Add-ons FluidStore put here, and on GNOME every extension of the person's own.
pub fn here(saved: &Value) -> Vec<Package> {
    let l = saved.as_array().into_iter().flatten().filter(|x| x["kde"].is_string());
    let mut out: Vec<Package> = l
        .filter(|x| {
            x["files"]
                .as_array()
                .is_some_and(|f| f.iter().any(|p| p.as_str().is_some_and(|p| Path::new(p).exists())))
        })
        .map(|x| Package {
            source: "kde".into(),
            id: s(x, "kde").into(),
            name: s(x, "name").into(),
            summary: kind(s(x, "group")).map_or("", |k| k.name).into(),
            version: s(x, "version").into(),
            what: "addon".into(),
            icon: s(x, "icon").into(),
            opens: true,
            ..Default::default()
        })
        .collect();
    for d in gnome_dir().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let Some(m) =
            std::fs::read_to_string(d.path().join("metadata.json")).ok().and_then(|t| json(&t).ok())
        else {
            continue;
        };
        if check_id(s(&m, "uuid")).is_ok() {
            out.push(Package {
                source: "gnome".into(),
                id: s(&m, "uuid").into(),
                name: s(&m, "name").into(),
                summary: s(&m, "description").lines().next().unwrap_or("").into(),
                version: number(&m["version"]).to_string(),
                what: "addon".into(),
                opens: true,
                ..Default::default()
            });
        }
    }
    out
}

pub fn updates(r: &dyn Runner, here: &[Package], saved: &Value) -> Vec<Package> {
    let sh = if here.iter().any(|p| p.source == "gnome") { shell(r) } else { String::new() };
    here.iter()
        .filter_map(|p| {
            let new = if p.source == "gnome" {
                let x =
                    json(&r.fetch(&format!("{GNOME}/extension-info/?uuid={}", encoded(&p.id)), None).ok()?)
                        .ok()?;
                let n = newest(&x, &sh);
                (n > p.version.parse().unwrap_or(0) && p.version != "0").then(|| n.to_string())?
            } else {
                let x = entry(r, &p.id).ok()?;
                let old = saved.as_array()?.iter().find(|x| x["kde"] == p.id.as_str())?;
                (s(&x, "changed") > s(old, "changed")).then(|| version(&x))?
            };
            Some(Package { new_version: new, ..p.clone() })
        })
        .collect()
}

/// Installs or updates one add-on, and says what to remember about it.
pub fn install(
    r: &dyn Runner,
    a: &Value,
    dir: &Path,
    saved: &Value,
    tell: Tell,
    stop: &AtomicBool,
) -> Result<Value, Error> {
    let id = s(a, "id");
    std::fs::create_dir_all(dir).map_err(io)?;
    if s(a, "source") == "gnome" {
        let id = check_id(id)?;
        let to = dir.join("extension.zip");
        r.download(
            &format!(
                "{GNOME}/download-extension/{}.shell-extension.zip?shell_version={}",
                encoded(id),
                shell(r)
            ),
            &to,
            tell,
            stop,
        )?;
        let done = r.change(
            &Plan::new("gnome-extensions", &["install", "--force", &to.to_string_lossy()]),
            tell,
            stop,
        );
        let _ = std::fs::remove_file(to);
        done?;
        // GNOME only sees a new extension after the next sign-in, so a failure here is normal.
        let _ = r.change(&Plan::new("gnome-extensions", &["enable", id]), tell, stop);
        return Ok(Value::Null);
    }
    let x = entry(r, id)?;
    let k = kind_of(&x, six(r)).ok_or(Error::Unsupported)?;
    let old = saved.as_array().and_then(|l| l.iter().find(|x| x["kde"] == id));
    let all = files(&x);
    let want = Some(s(a, "file")).filter(|f| !f.is_empty()).or(old.map(|o| s(o, "file"))).unwrap_or("");
    let (name, url, _) = all
        .iter()
        .find(|f| f.0 == want)
        .or(all.first())
        .ok_or_else(|| Error::Failed("This one has no file FluidStore can use.".into()))?;
    let work = dir.join(format!("addon-{id}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(work.join("x")).map_err(io)?;
    let done = (|| {
        let base = Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let got = work.join(format!("download.{}", base.rsplit('.').next().unwrap_or("")));
        r.download(url, &got, tell, stop)?;
        tell(Progress { percent: Some(100), step: "Unpacking".into(), ..Default::default() });
        unpack(r, &got, base, &work.join("x"), tell, stop)?;
        let to = desktop::data_home().ok_or(Error::Unsupported)?.join(k.to);
        place(k, &work.join("x"), &to, &slug(s(&x, "name"), id), old)
    })();
    let _ = std::fs::remove_dir_all(&work);
    let put = done?;
    tell(Progress {
        out: put.iter().map(|p| format!("Added {}\n", p.display())).collect(),
        ..Default::default()
    });
    if let Some(o) = old {
        // Parts the new version doesn't have any more.
        remove_files(o, &put);
    }
    Ok(
        json!({ "kde": id, "name": plain(s(&x, "name")), "group": k.id, "version": version(&x), "changed": x["changed"], "file": name, "icon": picture(s(&x, "previewpic1")), "files": put.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>() }),
    )
}

fn io(e: std::io::Error) -> Error {
    Error::Failed(format!("The add-on couldn't be saved: {e}"))
}

fn slug(name: &str, id: &str) -> String {
    let n: String =
        name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ' ').take(40).collect();
    format!("{}-{id}", n.trim().replace(' ', "-"))
}

fn unpack(
    r: &dyn Runner,
    file: &Path,
    name: &str,
    to: &Path,
    tell: Tell,
    stop: &AtomicBool,
) -> Result<(), Error> {
    let low = name.to_lowercase();
    let (f, t) = (file.to_string_lossy(), to.to_string_lossy());
    if [".colors", ".png", ".jpg", ".jpeg", ".webp"].iter().any(|e| low.ends_with(e)) {
        let n: String = name.chars().filter(|c| c.is_alphanumeric() || " ._-()".contains(*c)).collect();
        return std::fs::copy(file, to.join(n.trim_start_matches('.'))).map(|_| ()).map_err(io);
    }
    // Some archives have the wrong ending, so look at how the file starts.
    let mut head = [0u8; 2];
    let _ = std::fs::File::open(file).and_then(|mut f| std::io::Read::read(&mut f, &mut head));
    if &head == b"PK" {
        // Exit code 1 is only a warning.
        r.change(&Plan::new("unzip", &["-q", "-o", &f, "-d", &t]).ok(&[1]), tell, stop)
    } else {
        r.change(
            &Plan::new(
                "tar",
                &["--extract", "--no-same-owner", "--no-same-permissions", "--file", &f, "--directory", &t],
            ),
            tell,
            stop,
        )
    }
}

/// Every folder in `d`, the outer ones first. Links are never followed.
fn folders(d: &Path, deep: usize) -> Vec<PathBuf> {
    let mut out = vec![d.to_path_buf()];
    let mut at = 0;
    while at < out.len() && out.len() < 20_000 {
        let here = out[at].clone();
        at += 1;
        if here.strip_prefix(d).map_or(0, |p| p.components().count()) >= deep {
            continue;
        }
        let mut l: Vec<PathBuf> = std::fs::read_dir(&here)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.file_type().is_ok_and(|t| t.is_dir()))
            .map(|f| f.path())
            .collect();
        l.sort();
        out.extend(l);
    }
    out
}

fn plugin_id(d: &Path) -> Option<String> {
    let id = if let Ok(t) = std::fs::read_to_string(d.join("metadata.json")) {
        s(&json(&t).ok()?["KPlugin"], "Id").to_string()
    } else {
        let t = std::fs::read_to_string(d.join("metadata.desktop")).ok()?;
        t.lines().find_map(|l| l.strip_prefix("X-KDE-PluginInfo-Name=")).unwrap_or("").trim().to_string()
    };
    clean(&id)
}

/// A name that can only be one folder or file.
fn clean(n: &str) -> Option<String> {
    let ok = !n.is_empty()
        && n.len() < 200
        && !n.starts_with('.')
        && !n.contains(['/', '\\'])
        && !n.contains(char::is_control);
    ok.then(|| n.to_string())
}

/// Moves the parts of an unpacked add-on to where Plasma looks for them.
fn place(k: &Kind, from: &Path, to: &Path, name: &str, old: Option<&Value>) -> Result<Vec<PathBuf>, Error> {
    let mut put: Vec<(PathBuf, PathBuf)> = vec![];
    let named = |d: &Path| if d == from { Some(name.to_string()) } else { clean(d.file_name()?.to_str()?) };
    let mut inside: Vec<PathBuf> = vec![];
    for d in folders(from, 5) {
        // What is inside something already found belongs to it.
        if inside.iter().any(|i| d.starts_with(i)) {
            continue;
        }
        let hit = match k.shape {
            Pack => plugin_id(&d),
            Folder(marks) => {
                marks.iter().any(|m| d.join(m).symlink_metadata().is_ok()).then(|| named(&d)).flatten()
            }
            Pictures => (d.join("contents/images").is_dir()).then(|| named(&d)).flatten(),
            Files(_) => None,
        };
        if let Some(n) = hit {
            inside.push(d.clone());
            put.push((d, to.join(n)));
            continue;
        }
        let ends: &[&str] = match k.shape {
            Files(e) => e,
            Pictures => &["png", "jpg", "jpeg", "webp"],
            _ => continue,
        };
        let mut l: Vec<PathBuf> = std::fs::read_dir(&d)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
            .map(|f| f.path())
            .collect();
        l.sort();
        for f in l {
            let e = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if let (true, Some(n)) =
                (ends.contains(&e.as_str()), f.file_name().and_then(|n| n.to_str()).and_then(clean))
            {
                put.push((f.clone(), to.join(n)));
            }
        }
    }
    if put.is_empty() {
        return Err(Error::Failed(
            "The download doesn't hold what its page says, so nothing was added.".into(),
        ));
    }
    let mine = |p: &Path| {
        old.is_some_and(|o| o["files"].as_array().is_some_and(|l| l.iter().any(|x| x.as_str() == p.to_str())))
    };
    if let Some((_, p)) = put.iter().find(|(_, p)| p.symlink_metadata().is_ok() && !mine(p)) {
        return Err(Error::Failed(format!(
            "{} is already on this computer and didn't come from FluidStore, so it was left alone.",
            p.file_name().unwrap_or_default().to_string_lossy()
        )));
    }
    std::fs::create_dir_all(to).map_err(io)?;
    for (f, p) in &put {
        wipe(p);
        // Moving fails between two disks, and then the tool that copies links as links helps.
        if std::fs::rename(f, p).is_err() {
            let ok = std::process::Command::new("cp")
                .args(["-a", "--"])
                .arg(f)
                .arg(p)
                .status()
                .is_ok_and(|s| s.success());
            if !ok {
                return Err(Error::Failed("The add-on couldn't be copied into place.".into()));
            }
        }
    }
    Ok(put.into_iter().map(|x| x.1).collect())
}

fn wipe(p: &Path) {
    let Ok(m) = p.symlink_metadata() else { return };
    let _ = if m.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
}

/// Deletes what was written down for an add-on, except `keep`. Only below the folders add-ons live in.
fn remove_files(note: &Value, keep: &[PathBuf]) {
    let Some(home) = desktop::data_home() else { return };
    for p in note["files"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).map(PathBuf::from) {
        let ok = KINDS.iter().any(|k| p.parent() == Some(&home.join(k.to))) && p.file_name().is_some();
        if ok && !keep.contains(&p) {
            wipe(&p);
        }
    }
}

pub fn remove(
    r: &dyn Runner,
    source: &str,
    id: &str,
    saved: &Value,
    tell: Tell,
    stop: &AtomicBool,
) -> Result<(), Error> {
    if source == "gnome" {
        return r.change(&Plan::new("gnome-extensions", &["uninstall", check_id(id)?]), tell, stop);
    }
    let note = saved
        .as_array()
        .and_then(|l| l.iter().find(|x| x["kde"] == id))
        .ok_or_else(|| Error::Missing(id.into()))?;
    remove_files(note, &[]);
    Ok(())
}

/// Switches the desktop to an add-on, or opens the settings page where it is switched on.
/// Returns what to tell the person.
pub fn apply(r: &dyn Runner, source: &str, id: &str, saved: &Value) -> Result<String, Error> {
    if source == "gnome" {
        r.read(&Plan::new("gnome-extensions", &["enable", check_id(id)?]), SOON).map_err(|_| {
            Error::Failed("GNOME doesn't see it yet. Sign out and in once, then try again.".into())
        })?;
        return Ok("It's on".into());
    }
    let n = saved
        .as_array()
        .and_then(|l| l.iter().find(|x| x["kde"] == id))
        .ok_or_else(|| Error::Missing(id.into()))?;
    let first = n["files"][0].as_str().unwrap_or("");
    let path = Path::new(first);
    let (base, stem) = (
        path.file_name().unwrap_or_default().to_string_lossy(),
        path.file_stem().unwrap_or_default().to_string_lossy(),
    );
    let go =
        |p: &str, a: &[&str]| r.read(&Plan::new(p, a), SOON).map(|_| "Your desktop uses it now".to_string());
    let open = |page: &str, say: &str| {
        let p =
            ["systemsettings", "systemsettings5"].into_iter().find(|p| r.has(p)).ok_or(Error::Unsupported)?;
        r.start(&Plan::new(p, &[page])).map(|_| say.to_string())
    };
    log::note(&format!("use {} {first}", s(n, "group")));
    match s(n, "group") {
        "global" => go("plasma-apply-lookandfeel", &["--apply", &base]),
        "colors" => go("plasma-apply-colorscheme", &[&stem]),
        "style" => go("plasma-apply-desktoptheme", &[&base]),
        "cursors" => go("plasma-apply-cursortheme", &[&base]),
        "wallpapers" => go("plasma-apply-wallpaperimage", &[first]),
        "icons" => open("kcm_icons", "Pick it in the window that opens"),
        "splash" => open("kcm_splashscreen", "Pick it in the window that opens"),
        "windows" => open("kcm_kwindecoration", "Pick it in the window that opens"),
        "scripts" => open("kcm_kwin_scripts", "Turn it on in the window that opens"),
        "effects" => open("kcm_kwin_effects", "Turn it on in the window that opens"),
        "switch" => open("kcm_kwintabbox", "Pick it in the window that opens"),
        _ => Ok("Right-click your desktop or panel, choose Add Widgets, then drag it out".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: u32, more: Value) -> Value {
        let mut v = json!({ "id": 7, "name": "Night &amp; Day", "typeid": kind, "summary": "", "changed": "2026-03-29T01:02:26+00:00", "downloads": "12", "previewpic1": "https://evil.example/x.png", "downloadname1": "Night.tar.xz", "downloadlink1": "https://files06.pling.com/x/Night.tar.xz", "downloadsize1": 5 });
        for (k, x) in more.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }

    #[test]
    fn reads_the_kde_store() {
        let v = kde_card(&item(722, json!({})), true).unwrap();
        assert_eq!(
            (
                v["name"].as_str(),
                v["group"].as_str(),
                v["version"].as_str(),
                v["icon"].is_null(),
                v["downloads"].as_u64()
            ),
            (Some("Night & Day"), Some("global"), Some("2026-03-29"), true, Some(12))
        );
        assert!(kde_card(&item(999, json!({})), true).is_none(), "a kind Plasma can't use");
        for bad in [
            "https://evil.example/Night.tar.xz",
            "https://notpling.com/x.tar.xz",
            "http://files.pling.com/x.tar.xz",
        ] {
            assert!(files(&item(722, json!({ "downloadlink1": bad }))).is_empty(), "{bad}");
        }
        assert!(
            files(&item(722, json!({ "downloadname1": "x-1.pkg.tar.zst" }))).is_empty()
                && files(&item(722, json!({ "downloadname1": "setup.sh" }))).is_empty()
        );
        assert_eq!(
            newest(
                &json!({ "shell_version_map": { "48": { "version": 3 }, "49": { "version": 5 }, "49.1": { "version": 6 } } }),
                "49"
            ),
            6
        );
    }

    #[cfg(unix)]
    #[test]
    fn puts_parts_in_place_and_nothing_else() {
        let t = std::env::temp_dir().join(format!("fs-addon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let w = |p: &str, x: &str| {
            let p = t.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, x).unwrap();
        };
        w("a/Clock/metadata.json", r#"{"KPlugin":{"Id":"org.example.clock"}}"#);
        w("a/Clock/contents/ui/main.qml", "x");
        w("a/README", "x");
        let to = t.join("plasmoids");
        let l = place(kind("widgets").unwrap(), &t.join("a"), &to, "Clock-7", None).unwrap();
        assert_eq!(l, [to.join("org.example.clock")]);
        assert!(to.join("org.example.clock/contents/ui/main.qml").is_file());
        // The same folder again, but not from FluidStore: it stays as it is.
        w("b/metadata.json", r#"{"KPlugin":{"Id":"org.example.clock"}}"#);
        assert!(place(kind("widgets").unwrap(), &t.join("b"), &to, "x", None).is_err());
        w("c/metadata.json", r#"{"KPlugin":{"Id":"../../evil"}}"#);
        assert!(place(kind("widgets").unwrap(), &t.join("c"), &to, "x", None).is_err());
        w("d/Dawn.colors", "x");
        w("d/sub/Dusk.colors", "x");
        w("d/run.sh", "x");
        assert_eq!(
            place(kind("colors").unwrap(), &t.join("d"), &t.join("colors"), "x", None).unwrap().len(),
            2
        );
        std::fs::remove_dir_all(t).unwrap();
    }
}
