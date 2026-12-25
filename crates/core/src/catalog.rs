//! Flathub's public catalog: names, icons, pictures and descriptions of open source apps.
//! On Windows the same catalog describes apps that come from WinGet (see `windows.json`).
use crate::run::Runner;
use crate::source::{Error, Package};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

const API: &str = "https://flathub.org/api/v2";
pub const CATEGORIES: &[(&str, &str)] = &[
    ("office", "Work"),
    ("graphics", "Photo and design"),
    ("audiovideo", "Music and video"),
    ("network", "Internet and social"),
    ("game", "Games"),
    ("development", "Developer tools"),
    ("utility", "Utilities"),
    ("education", "Education"),
    ("science", "Science"),
    ("system", "System"),
    ("healthfitness", "Health"),
];

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// Only pictures from Flathub itself are shown.
fn picture(u: &str) -> &str {
    if u.starts_with("https://dl.flathub.org/") || u.starts_with("https://flathub.org/") {
        u
    } else {
        ""
    }
}

/// WinGet ids for apps that are also on Windows. Each one was checked against the WinGet list.
fn windows() -> &'static HashMap<String, String> {
    static M: OnceLock<HashMap<String, String>> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(include_str!("windows.json")).expect("windows.json is valid"))
}

/// A catalog entry as the store shows it, or nothing when this system can't use it.
fn card(h: &Value) -> Option<Value> {
    let id = s(h, "app_id");
    if id.is_empty() || s(h, "name").is_empty() {
        return None;
    }
    let (source, pkg, origin) = if cfg!(windows) {
        ("winget", windows().get(id)?.as_str(), "winget")
    } else {
        ("flatpak", id, "flathub")
    };
    let what = match s(h, "type") {
        "console-application" => "cli",
        "addon" | "extension" => "addon",
        "runtime" | "localization" | "driver" | "generic" => return None,
        _ if s(h, "main_categories") == "game"
            || h["main_categories"].as_array().is_some_and(|a| a.iter().any(|c| c == "game")) =>
        {
            "game"
        }
        _ => "app",
    };
    let p = Package {
        source: source.into(),
        id: pkg.into(),
        name: s(h, "name").into(),
        summary: s(h, "summary").into(),
        origin: origin.into(),
        what: what.into(),
        icon: picture(s(h, "icon")).into(),
        ..Default::default()
    };
    let mut v = serde_json::to_value(p).ok()?;
    v["flathub"] = json!(id);
    v["dev"] = h["developer_name"].clone();
    v["foss"] = h["is_free_license"].clone();
    v["license"] = h["project_license"].clone();
    v["verified"] = h["verification_verified"].clone();
    Some(v)
}

fn cards(text: &str) -> Result<Vec<Value>, Error> {
    let v: Value = serde_json::from_str(text).map_err(|e| Error::Unreadable(e.to_string()))?;
    Ok(v["hits"].as_array().into_iter().flatten().filter_map(card).collect())
}

/// Password managers, VPNs, encryption and so on. The catalog has no category of its own for these, so
/// this joins its Security tag with a search for the two kinds that often lack it.
fn security(r: &dyn Runner) -> Result<Vec<Value>, Error> {
    let ask = |b: Value| r.fetch(&format!("{API}/search"), Some(&b.to_string())).and_then(|t| cards(&t));
    let mut l = ask(
        json!({ "query": "", "filters": [{ "filterType": "sub_categories", "value": "Security" }], "hits_per_page": 100 }),
    )?;
    for w in ["password", "vpn"] {
        let more = ask(json!({ "query": w, "filters": [] })).unwrap_or_default();
        l.extend(
            more.into_iter()
                .filter(|c| format!("{} {}", s(c, "name"), s(c, "summary")).to_lowercase().contains(w)),
        );
    }
    let mut seen = std::collections::HashSet::new();
    l.retain(|c| seen.insert(s(c, "flathub").to_string()));
    // The well-known ones first.
    let first = [
        "com.bitwarden.desktop",
        "org.keepassxc.KeePassXC",
        "com.protonvpn.www",
        "org.cryptomator.Cryptomator",
        "me.proton.Pass",
        "com.belmoussaoui.Authenticator",
    ];
    l.sort_by_key(|c| first.iter().position(|f| *f == s(c, "flathub")).unwrap_or(first.len()));
    Ok(l)
}

/// `list` is popular, trending, recently-added, recently-updated, security or a category.
pub fn browse(r: &dyn Runner, list: &str, page: u32) -> Result<Vec<Value>, Error> {
    if list == "security" {
        return if page > 1 { Ok(vec![]) } else { security(r) };
    }
    let known = CATEGORIES.iter().any(|c| c.0 == list);
    if !known && !["popular", "trending", "recently-added", "recently-updated"].contains(&list) {
        return Err(Error::Failed("There is no such list.".into()));
    }
    // Far fewer apps are on Windows too, so ask for more to fill a page.
    let n = if cfg!(windows) { 250 } else { 48 };
    cards(&r.fetch(
        &format!(
            "{API}/collection/{}{list}?page={}&per_page={n}",
            if known { "category/" } else { "" },
            page.max(1)
        ),
        None,
    )?)
}

pub fn search(r: &dyn Runner, q: &str) -> Result<Vec<Value>, Error> {
    cards(&r.fetch(&format!("{API}/search"), Some(&json!({ "query": q, "filters": [] }).to_string()))?)
}

/// Flathub's app of the day, by id.
pub fn pick(r: &dyn Runner, day: &str) -> Result<Value, Error> {
    if day.len() != 10 || !day.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(Error::Failed("That isn't a date.".into()));
    }
    let v: Value = serde_json::from_str(&r.fetch(&format!("{API}/app-picks/app-of-the-day/{day}"), None)?)
        .map_err(|e| Error::Unreadable(e.to_string()))?;
    details(r, s(&v, "app_id"))
}

/// Everything about one app: description, pictures, versions, permissions, size.
pub fn details(r: &dyn Runner, id: &str) -> Result<Value, Error> {
    let id = crate::source::check_id(id)?;
    if id.contains('/') {
        return Err(Error::BadId(id.into()));
    }
    let a: Value = serde_json::from_str(&r.fetch(&format!("{API}/appstream/{id}"), None)?)
        .map_err(|e| Error::Unreadable(e.to_string()))?;
    let sum: Value = r
        .fetch(&format!("{API}/summary/{id}"), None)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let shots: Vec<Value> = a["screenshots"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let w = |z: &Value| s(z, "width").parse::<u32>().unwrap_or(0);
            let mut z: Vec<&Value> = x["sizes"].as_array()?.iter().filter(|z| !picture(s(z, "src")).is_empty()).collect();
            z.sort_by_key(|z| w(z));
            let best = z.iter().find(|z| w(z) >= 700).or(z.last())?;
            Some(json!({ "url": best["src"], "w": w(best), "h": s(best, "height").parse::<u32>().unwrap_or(0), "caption": x["caption"] }))
        })
        .take(8)
        .collect();
    let releases: Vec<Value> = a["releases"].as_array().into_iter().flatten().take(12).map(|x| json!({ "version": x["version"], "time": s(x, "timestamp").parse::<i64>().ok(), "text": plain(s(x, "description")) })).collect();
    let free = s(&a, "project_license");
    Ok(json!({
        "flathub": id, "name": a["name"], "summary": a["summary"], "text": plain(s(&a, "description")), "dev": a["developer_name"], "icon": picture(s(&a, "icon")), "shots": shots,
        "version": releases.first().map(|x| x["version"].clone()), "releases": releases, "license": free, "foss": a["is_free_license"].as_bool(), "home": web(s(&a["urls"], "homepage")), "code": web(s(&a["urls"], "vcs_browser")), "issues": web(s(&a["urls"], "bugtracker")),
        "download": sum["download_size"], "installed": sum["installed_size"], "updated": sum["timestamp"], "perms": perms(&sum["metadata"]["permissions"]), "categories": a["categories"],
        "source": if cfg!(windows) { "winget" } else { "flatpak" }, "id": if cfg!(windows) { windows().get(id).cloned().unwrap_or_default() } else { id.to_string() }, "origin": if cfg!(windows) { "winget" } else { "flathub" },
        "type": if a["categories"].as_array().is_some_and(|c| c.iter().any(|x| x == "Game")) { "game" } else { "app" },
    }))
}

fn web(u: &str) -> &str {
    if u.starts_with("https://") || u.starts_with("http://") {
        u
    } else {
        ""
    }
}

/// What a sandboxed app may use, in everyday words.
fn perms(p: &Value) -> Vec<&'static str> {
    let has = |k: &str, w: &str| {
        p[k].as_array()
            .is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|x| x.split(':').next() == Some(w))))
    };
    let mut v = vec![];
    if p.is_null() {
        return v;
    }
    if has("shared", "network") {
        v.push("network");
    }
    if has("filesystems", "host") || has("filesystems", "home") {
        v.push("files");
    } else {
        v.push("picked");
    }
    if has("sockets", "pulseaudio") {
        v.push("sound");
    }
    if has("devices", "all") {
        v.push("devices");
    }
    v
}

/// Turns the catalog's simple HTML into plain text. The store never shows HTML from outside.
pub fn plain(h: &str) -> String {
    let (mut out, mut tag, mut in_tag) = (String::new(), String::new(), false);
    for c in h.chars() {
        match c {
            '<' => (in_tag, tag) = (true, String::new()),
            '>' if in_tag => {
                in_tag = false;
                match tag.split([' ', '/']).find(|t| !t.is_empty()).unwrap_or("") {
                    "li" if !tag.starts_with('/') => out.push_str("\n• "),
                    "p" | "ul" | "ol" => out.push_str("\n\n"),
                    "br" => out.push('\n'),
                    _ => {}
                }
            }
            c if in_tag => tag.push(c),
            c if c.is_whitespace() => {
                if !out.ends_with(char::is_whitespace) {
                    out.push(' ');
                }
            }
            c => out.push(c),
        }
    }
    let out = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    let mut lines: Vec<&str> = vec![];
    for l in out.lines().map(str::trim) {
        if !(l.is_empty() && lines.last().is_none_or(|x| x.is_empty())) && l != "•" {
            lines.push(l);
        }
    }
    lines.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_plain_text() {
        let t = plain("<p>Paint &amp; draw\n   freely.</p><ul><li>One</li><li>Two <em>x</em></li></ul><script>alert(1)</script>");
        assert_eq!(t, "Paint & draw freely.\n\n• One\n• Two x\n\nalert(1)");
        assert!(!t.contains('<'));
        assert_eq!(plain(""), "");
    }

    #[test]
    fn reads_permissions_in_plain_words() {
        assert_eq!(
            perms(
                &json!({"shared":["network","ipc"],"filesystems":["home:ro"],"sockets":["pulseaudio"],"devices":["dri"]})
            ),
            ["network", "files", "sound"]
        );
        assert_eq!(perms(&json!({"filesystems":["xdg-config/x:ro"]})), ["picked"]);
        assert!(perms(&Value::Null).is_empty());
    }

    #[test]
    fn windows_list_is_valid() {
        assert!(windows().len() > 60);
        for (a, b) in windows() {
            assert!(
                crate::source::check_id(a).is_ok() && crate::source::check_id(b).is_ok() && b.contains('.'),
                "{a} {b}"
            );
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn reads_a_page_and_skips_foreign_pictures() {
        let v = cards(r#"{"hits":[{"app_id":"org.example.P","name":"P","type":"desktop-application","main_categories":"game","icon":"https://evil.example/x.png"},{"app_id":"org.example.Rt","name":"Rt","type":"runtime"},{"name":"no id"}]}"#).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0]["type"].as_str(), v[0]["icon"].as_str()), (Some("game"), None));
        assert!(cards("<html>").is_err());
    }
}
