//! Web apps: websites in a window of their own, opened by a browser that is already on the computer.
use crate::desktop::{self, quote, Menu};
use crate::run::{find, Runner};
use crate::source::{Error, Package};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Site {
    pub name: String,
    pub url: String,
    pub cat: String,
    pub color: String,
    pub summary: String,
    /// On a phone this site only says to use a computer or its app.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desk: bool,
}

pub fn sites() -> &'static [Site] {
    static S: OnceLock<Vec<Site>> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str(include_str!("web.json")).expect("web.json is valid"))
}

/// A web address that is safe to put on a command line: https, a real host, nothing odd.
pub fn check(url: &str) -> Result<String, Error> {
    let bad = || Error::Failed("That isn't a web address. Type one like https://example.org".into());
    let u = url.trim();
    let u = if u.contains("://") { u.to_string() } else { format!("https://{u}") };
    let rest = u.strip_prefix("https://").ok_or_else(|| {
        Error::Failed("Only secure addresses that start with https:// can be web apps.".into())
    })?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let ok = host.contains('.')
        && !host.starts_with(['.', '-'])
        && !host.ends_with('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))
        && u.len() < 400
        && rest.chars().all(|c| c.is_ascii_alphanumeric() || "-._~:/?#@!&=+,%".contains(c));
    if !ok {
        return Err(bad());
    }
    Ok(if rest == host { format!("{u}/") } else { u })
}

pub fn host(url: &str) -> &str {
    url.trim_start_matches("https://").split(['/', '?', '#', ':']).next().unwrap_or("")
}

fn slug(url: &str) -> String {
    let s: String = url
        .trim_start_matches("https://")
        .trim_end_matches('/')
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    s.chars().take(80).collect()
}

/// The browser that opens web apps, and how to start it. Firefox has no such window on Linux.
pub fn browser() -> Option<(&'static str, Vec<String>)> {
    if cfg!(windows) {
        let l = [
            ("Chrome", "Google\\Chrome\\Application\\chrome.exe"),
            ("Edge", "Microsoft\\Edge\\Application\\msedge.exe"),
            ("Brave", "BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
            ("Vivaldi", "Vivaldi\\Application\\vivaldi.exe"),
        ];
        let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
            .collect();
        return l.iter().find_map(|(n, p)| {
            roots
                .iter()
                .map(|r| r.join(p))
                .find(|p| p.is_file())
                .map(|p| (*n, vec![p.to_string_lossy().into_owned()]))
        });
    }
    let l = [
        ("Chrome", "google-chrome-stable"),
        ("Chrome", "google-chrome"),
        ("Brave", "brave-browser"),
        ("Brave", "brave"),
        ("Edge", "microsoft-edge-stable"),
        ("Edge", "microsoft-edge"),
        ("Chromium", "chromium"),
        ("Chromium", "chromium-browser"),
        ("Vivaldi", "vivaldi-stable"),
        ("Vivaldi", "vivaldi"),
    ];
    if let Some((n, p)) = l.iter().find_map(|(n, p)| find(p).map(|p| (*n, p))) {
        return Some((n, vec![p.to_string_lossy().into_owned()]));
    }
    let f = [
        ("Chrome", "com.google.Chrome"),
        ("Brave", "com.brave.Browser"),
        ("Chromium", "org.chromium.Chromium"),
        ("Edge", "com.microsoft.Edge"),
        ("Ungoogled Chromium", "io.github.ungoogled_software.ungoogled_chromium"),
        ("Vivaldi", "com.vivaldi.Vivaldi"),
    ];
    let dirs =
        [Some(PathBuf::from("/var/lib/flatpak/app")), desktop::data_home().map(|d| d.join("flatpak/app"))];
    f.iter()
        .find(|(_, id)| dirs.iter().flatten().any(|d| d.join(id).is_dir()))
        .map(|(n, id)| (*n, vec!["flatpak".into(), "run".into(), id.to_string()]))
}

/// Browsers that can open web apps and that this computer can get, the best choice first. Chromium leads
/// on Linux because it is open source. Every id was checked in its store.
#[rustfmt::skip]
const BROWSERS: &[(&str, &[(&str, &str)])] = &[
    ("Chromium", &[("flatpak", "org.chromium.Chromium"), ("snap", "chromium"), ("dnf", "chromium"), ("pacman", "chromium"), ("zypper", "chromium"), ("apk", "chromium"), ("apt", "chromium")]),
    ("Chrome", &[("flatpak", "com.google.Chrome"), ("winget", "Google.Chrome"), ("choco", "googlechrome")]),
    ("Brave", &[("flatpak", "com.brave.Browser"), ("snap", "brave"), ("winget", "Brave.Brave"), ("choco", "brave")]),
    ("Edge", &[("flatpak", "com.microsoft.Edge"), ("winget", "Microsoft.Edge"), ("choco", "microsoft-edge")]),
    ("Vivaldi", &[("flatpak", "com.vivaldi.Vivaldi"), ("snap", "vivaldi"), ("winget", "Vivaldi.Vivaldi"), ("choco", "vivaldi")]),
];

/// `flathub` says whether Flatpak knows its big catalog, which is where these come from.
pub fn offers(r: &dyn Runner, flathub: bool) -> Vec<Package> {
    let can =
        |s: &str| crate::sources::get(s).is_some_and(|x| r.has(x.program())) && (s != "flatpak" || flathub);
    let l = BROWSERS.iter().filter_map(|(name, from)| {
        let (source, id) = from.iter().find(|(s, _)| can(s))?;
        Some(Package {
            source: source.to_string(),
            id: id.to_string(),
            name: name.to_string(),
            origin: if *source == "flatpak" { "flathub".into() } else { String::new() },
            what: "app".into(),
            ..Default::default()
        })
    });
    l.collect()
}

pub fn package(s: &Site) -> Package {
    Package {
        source: "web".into(),
        id: s.url.clone(),
        name: s.name.clone(),
        summary: s.summary.clone(),
        what: "web".into(),
        icon: format!("sites/{}.png", slug(&s.url)),
        ..Default::default()
    }
}

pub fn search(q: &str, phone: bool) -> Vec<Package> {
    let q = q.to_lowercase();
    let w: Vec<&str> = q.split_whitespace().collect();
    sites()
        .iter()
        .filter(|s| {
            !w.is_empty()
                && !(phone && s.desk)
                && w.iter()
                    .all(|w| format!("{} {} {} web app", s.name, s.summary, s.cat).to_lowercase().contains(w))
        })
        .map(package)
        .collect()
}

/// A web app someone added.
pub fn added(url: &str, name: &str, icon: String) -> Package {
    Package {
        // The icons that come with FluidStore are sharper than what an older version saved.
        icon: match sites().iter().find(|s| s.url == url) {
            Some(s) => package(s).icon,
            None => icon,
        },
        summary: sites()
            .iter()
            .find(|s| s.url == url)
            .map_or_else(|| host(url).to_string(), |s| s.summary.clone()),
        opens: true,
        ..package(&Site {
            name: name.into(),
            url: url.into(),
            cat: String::new(),
            color: String::new(),
            summary: String::new(),
            desk: false,
        })
    }
}

/// Web apps that FluidStore put on this computer.
pub fn here(menu: &Menu, saved: &serde_json::Value) -> Vec<Package> {
    let p = added;
    if cfg!(windows) {
        let l = saved.as_array().into_iter().flatten();
        return l
            .filter_map(|x| Some((x["web"].as_str()?, x["name"].as_str()?)))
            .filter(|(_, n)| shortcut(n).is_some_and(|f| f.is_file()))
            .map(|(u, n)| p(u, n, String::new()))
            .collect();
    }
    menu.entries
        .iter()
        .filter(|e| !e.web.is_empty())
        .map(|e| p(&e.web, &e.name, menu.icon(&e.icon)))
        .collect()
}

/// A name that is fine as a file name and as one line of a launcher entry.
pub fn clean_name(name: &str, url: &str) -> String {
    let n: String =
        name.chars().filter(|c| !c.is_control() && !"\\/:*?\"<>|".contains(*c)).take(60).collect();
    let n = n.trim().trim_matches('.').trim().to_string();
    if n.is_empty() {
        host(url).to_string()
    } else {
        n
    }
}

/// The icon as a PNG: the one the screens hand over, or else the site's own.
pub fn png(r: &dyn Runner, url: &str, drawn: &str) -> Option<Vec<u8>> {
    drawn
        .strip_prefix("data:image/png;base64,")
        .and_then(|b| base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b).ok())
        .filter(|b| b.len() < 1 << 20 && png_size(b).is_some())
        .or_else(|| site_icon(r, url))
}

pub fn add(r: &dyn Runner, url: &str, name: &str, drawn: &str) -> Result<(), Error> {
    let url = check(url)?;
    let name = clean_name(name, &url);
    let (_, cmd) = browser().ok_or_else(|| Error::Failed("Web apps need Chrome, Chromium, Edge, Brave or Vivaldi on this computer. Get one first, then try again.".into()))?;
    let io = |e: std::io::Error| Error::Failed(format!("The web app couldn't be saved: {e}"));
    let png = png(r, &url, drawn);
    if cfg!(windows) {
        return add_windows(r, &url, &name, &cmd[0], png);
    }
    let data = desktop::data_home().ok_or(Error::Unsupported)?;
    let id = format!("fluidstore-web-{}", slug(&url));
    let icons = data.join("icons/hicolor");
    let mut icon = "applications-internet".to_string();
    let put = |p: PathBuf, b: &[u8]| {
        std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(p, b)).map_err(io)
    };
    if let Some(b) = png {
        put(icons.join("256x256/apps").join(format!("{id}.png")), &b)?;
        icon = id.clone();
    } else if drawn.starts_with("<svg") && drawn.len() < 50_000 && !drawn.contains("<script") {
        put(icons.join("scalable/apps").join(format!("{id}.svg")), drawn.as_bytes())?;
        icon = id.clone();
    }
    let exec: Vec<String> = cmd.iter().cloned().chain([format!("--app={url}")]).map(|w| quote(&w)).collect();
    let cat = match sites().iter().find(|s| s.url == url).map_or("", |s| &s.cat) {
        "Video" | "Music" => "AudioVideo;",
        "Work" | "Google" => "Office;",
        "Create" => "Graphics;",
        "Developers" => "Development;",
        "Learn" => "Education;",
        _ => "Network;",
    };
    put(data.join("applications").join(format!("{id}.desktop")), format!("[Desktop Entry]\nType=Application\nName={name}\nComment={}\nExec={}\nIcon={icon}\nTerminal=false\nCategories={cat}\nStartupWMClass={}\nX-FluidStore-Web={url}\n", host(&url), exec.join(" "), host(&url)).as_bytes())
}

pub fn remove(menu: &Menu, url: &str, name: &str) -> Result<(), Error> {
    let e = |e: std::io::Error| Error::Failed(e.to_string());
    if cfg!(windows) {
        return std::fs::remove_file(shortcut(&clean_name(name, url)).ok_or(Error::Unsupported)?).map_err(e);
    }
    let x = menu.entries.iter().find(|x| x.web == url).ok_or_else(|| Error::Missing(name.into()))?;
    std::fs::remove_file(&x.path).map_err(e)?;
    if let Some(d) = desktop::data_home().map(|d| d.join("icons/hicolor")) {
        let id = format!("fluidstore-web-{}", slug(url));
        let _ = std::fs::remove_file(d.join("256x256/apps").join(format!("{id}.png")));
        let _ = std::fs::remove_file(d.join("scalable/apps").join(format!("{id}.svg")));
    }
    Ok(())
}

// ---- the site's own icon ----

/// Finds the biggest icon the page offers and finishes it, so it fills its rounded square.
/// Nothing here is needed: without it the drawn icon is used.
fn site_icon(r: &dyn Runner, url: &str) -> Option<Vec<u8>> {
    let page = r.fetch(url, None).unwrap_or_default();
    let base = format!("https://{}", host(url));
    let mut todo = icon_links(&page, &base);
    todo.push(format!("{base}/apple-touch-icon.png"));
    todo.push(format!("{base}/favicon.ico"));
    let tmp = std::env::temp_dir().join(format!("fluidstore-icon-{}-{}", std::process::id(), slug(url)));
    let got = todo.into_iter().take(6).find_map(|u| {
        r.download(&u, &tmp, &mut |_| {}, &AtomicBool::new(false)).ok()?;
        if std::fs::metadata(&tmp).ok()?.len() > 1 << 20 {
            return None;
        }
        crate::picture::finish(&std::fs::read(&tmp).ok()?)
    });
    let _ = std::fs::remove_file(tmp);
    got
}

fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    let n = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    b.starts_with(b"\x89PNG\r\n\x1a\n").then(|| Some((n(16)?, n(20)?))).flatten()
}

/// Addresses of <link rel="apple-touch-icon"> and <link rel="icon"> pictures, biggest first.
fn icon_links(page: &str, base: &str) -> Vec<String> {
    let attr = |tag: &str, name: &str| {
        let low = tag.to_ascii_lowercase();
        let i = low.find(&format!(" {name}="))? + name.len() + 2;
        let v = &tag[i..];
        Some(match v.chars().next()? {
            q @ ('"' | '\'') => v[1..].split(q).next()?.to_string(),
            _ => v.split(|c: char| c.is_whitespace() || c == '>').next()?.to_string(),
        })
    };
    let mut l: Vec<(u32, String)> = page
        .split('<')
        .filter(|t| t.len() < 2000 && t.get(..5).is_some_and(|t| t.eq_ignore_ascii_case("link ")))
        .filter_map(|t| {
            let rel = attr(t, "rel")?.to_lowercase();
            let href = attr(t, "href")?.replace("&amp;", "&");
            let touch = rel.contains("apple-touch-icon") && !rel.contains("mask");
            if !touch && !(rel.split_whitespace().any(|r| r == "icon") && !href.contains(".svg")) {
                return None;
            }
            let size = attr(t, "sizes")
                .and_then(|s| s.split(['x', 'X']).next()?.parse().ok())
                .unwrap_or(if touch { 180 } else { 32 });
            let u = if href.starts_with("https://") {
                href
            } else if let Some(r) = href.strip_prefix("//") {
                format!("https://{r}")
            } else if href.contains("://") || href.starts_with("data:") {
                return None;
            } else {
                format!("{base}/{}", href.trim_start_matches('/'))
            };
            Some((size, u))
        })
        .collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l.into_iter().map(|x| x.1).collect()
}

// ---- Windows shortcuts ----

fn shortcut(name: &str) -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("APPDATA")?)
            .join("Microsoft\\Windows\\Start Menu\\Programs")
            .join(format!("{name}.lnk")),
    )
}

fn add_windows(
    _: &dyn Runner,
    url: &str,
    name: &str,
    browser: &str,
    png: Option<Vec<u8>>,
) -> Result<(), Error> {
    let io = |e: std::io::Error| Error::Failed(format!("The web app couldn't be saved: {e}"));
    let lnk = shortcut(name).ok_or(Error::Unsupported)?;
    if lnk.exists() {
        return Err(Error::Failed(format!("The Start menu already has something called {name}.")));
    }
    let mut icon = browser.to_string();
    if let (Some(b), Some(d)) =
        (png.filter(|b| png_size(b).is_some_and(|s| s.0 <= 256)), std::env::var_os("LOCALAPPDATA"))
    {
        let p = Path::new(&d)
            .join("io.github.lin8x.fluidstore")
            .join("web-icons")
            .join(format!("{}.ico", slug(url)));
        std::fs::create_dir_all(p.parent().unwrap()).map_err(io)?;
        std::fs::write(&p, ico(&b)).map_err(io)?;
        icon = p.to_string_lossy().into();
    }
    // The values travel as variables, so nothing in a name or address is read as a command.
    let script = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:FS_LNK); $s.TargetPath = $env:FS_BROWSER; $s.Arguments = '--app=' + $env:FS_URL; $s.IconLocation = $env:FS_ICON; $s.Save()";
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("FS_LNK", &lnk)
        .env("FS_BROWSER", browser)
        .env("FS_URL", url)
        .env("FS_ICON", icon);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let ok = c.status().map_err(io)?.success() && lnk.is_file();
    ok.then_some(()).ok_or_else(|| Error::Failed("Windows couldn't make the shortcut.".into()))
}

/// Windows icons can hold a PNG as it is, after a short table.
fn ico(png: &[u8]) -> Vec<u8> {
    let (w, h) = png_size(png).unwrap_or((0, 0));
    let mut v = vec![0, 0, 1, 0, 1, 0, w as u8, h as u8, 0, 0, 1, 0, 32, 0];
    v.extend((png.len() as u32).to_le_bytes());
    v.extend(22u32.to_le_bytes());
    v.extend(png);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_good() {
        assert!(sites().len() > 60);
        for s in sites() {
            assert_eq!(check(&s.url).unwrap(), s.url, "{}", s.name);
            assert!(
                s.color.len() == 6
                    && s.color.chars().all(|c| c.is_ascii_hexdigit())
                    && clean_name(&s.name, &s.url) == s.name
            );
        }
        assert!(search("youtube", false).len() == 2 && search("", false).is_empty());
    }

    #[test]
    fn every_site_has_its_picture() {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/app");
        for s in sites() {
            assert!(d.join(package(s).icon).is_file(), "{}", s.name);
        }
    }

    #[test]
    fn browser_names_are_fine_as_arguments() {
        for (n, from) in BROWSERS {
            for (s, id) in *from {
                assert!(
                    crate::sources::get(s).is_some() && crate::source::check_id(id).is_ok(),
                    "{n} {s} {id}"
                );
            }
        }
    }

    #[test]
    fn addresses_cannot_carry_commands() {
        assert_eq!(check("example.org").unwrap(), "https://example.org/");
        assert_eq!(check("https://example.org/a?b=c&d=1").unwrap(), "https://example.org/a?b=c&d=1");
        for bad in [
            "",
            "http://example.org",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://a",
            "https://ex ample.org",
            "https://example.org/\" --load-extension=x",
            "https://example.org/\nExec=x",
            "https://-x.org",
            "https://example.org/$(x)",
            "https://example.org/`x`",
            "https://user@example.org",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
        assert_eq!(clean_name("My\nExec=x: \"A\"/B", "https://example.org/"), "MyExec=x AB");
        assert_eq!(clean_name(" .. ", "https://example.org/x"), "example.org");
    }

    #[test]
    fn finds_the_sites_icon() {
        let l = icon_links("<head><link rel=\"icon\" href='/f.ico'><LINK rel=\"icon\" sizes=\"192x192\" href=\"/big.png?a=1&amp;b=2\"><link href=//cdn.example.org/t.png rel=apple-touch-icon><link rel=\"apple-touch-icon\" href=\"data:x\">", "https://example.org");
        assert_eq!(
            l,
            [
                "https://example.org/big.png?a=1&b=2",
                "https://cdn.example.org/t.png",
                "https://example.org/f.ico"
            ]
        );
        let mut p = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        p.extend([0, 0, 0, 180, 0, 0, 0, 180]);
        assert_eq!(png_size(&p), Some((180, 180)));
        assert_eq!(ico(&p)[6], 180);
        assert_eq!(png_size(b"GIF89a"), None);
    }
}
