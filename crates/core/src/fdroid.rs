//! F-Droid's catalogs of free Android apps. Their full list is about 80 MB, so it is read once a day,
//! piece by piece, and kept as a small file with only what the store shows.
use crate::run::{Runner, Tell};
use crate::source::{Error, Package};
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub struct Repo {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
}

pub const REPOS: &[Repo] = &[
    Repo { id: "fdroid", name: "F-Droid", url: "https://f-droid.org/repo" },
    Repo { id: "izzy", name: "IzzyOnDroid", url: "https://apt.izzysoft.de/fdroid/repo" },
];

/// What the Android system in Waydroid can run: Android 13 on a normal PC or an ARM one.
const SDK: u32 = 33;
fn processors() -> &'static [&'static str] {
    if cfg!(target_arch = "aarch64") {
        &["arm64-v8a", "armeabi-v7a"]
    } else {
        &["x86_64", "x86"]
    }
}

/// One app, with the newest version that runs here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Apk {
    pub id: String,
    pub repo: String,
    pub name: String,
    pub summary: String,
    pub text: String,
    pub icon: String,
    pub cats: Vec<String>,
    pub license: String,
    pub dev: String,
    pub home: String,
    pub code: String,
    pub version: String,
    pub number: u64,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    pub shots: Vec<String>,
    /// Milliseconds since 1970.
    pub updated: i64,
    pub notes: String,
    /// Things F-Droid warns about, such as ads or tracking.
    pub warn: Vec<String>,
}

type Text = HashMap<String, String>;
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Meta {
    name: Text,
    summary: Text,
    description: Text,
    icon: HashMap<String, File>,
    categories: Vec<String>,
    license: String,
    author_name: String,
    web_site: String,
    source_code: String,
    last_updated: i64,
    preferred_signer: String,
    screenshots: HashMap<String, HashMap<String, Vec<File>>>,
}
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct File {
    name: String,
    sha256: String,
    size: u64,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Version {
    file: File,
    manifest: Manifest,
    whats_new: Text,
    release_channels: Vec<String>,
    anti_features: HashMap<String, IgnoredAny>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Manifest {
    nativecode: Vec<String>,
    version_name: String,
    version_code: u64,
    uses_sdk: Sdk,
    signer: Signer,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Sdk {
    min_sdk_version: u32,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Signer {
    sha256: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Entry {
    metadata: Meta,
    versions: HashMap<String, Version>,
}

fn english<T: Clone + Default>(m: &HashMap<String, T>) -> T {
    ["en-US", "en", "en-GB"]
        .iter()
        .find_map(|l| m.get(*l))
        .or_else(|| m.iter().min_by_key(|x| x.0).map(|x| x.1))
        .cloned()
        .unwrap_or_default()
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn safe(name: &str) -> bool {
    name.starts_with('/')
        && !name.contains("..")
        && !name.contains(|c: char| c.is_control() || "\\\"'<> ".contains(c))
}

/// The entry as the store keeps it, or nothing when no version runs here.
fn slim(id: &str, repo: &Repo, e: Entry) -> Option<Apk> {
    let m = e.metadata;
    crate::source::check_id(id).ok()?;
    let v = e
        .versions
        .into_values()
        .filter(|v| {
            v.release_channels.is_empty()
                && v.manifest.uses_sdk.min_sdk_version <= SDK
                && v.file.name.ends_with(".apk")
                && safe(&v.file.name)
                && v.file.sha256.len() == 64
        })
        .filter(|v| {
            v.manifest.nativecode.is_empty()
                || v.manifest.nativecode.iter().any(|n| processors().contains(&n.as_str()))
        })
        // An app can be offered with two signatures. Android only updates between equal ones, so stay with one.
        .filter(|v| {
            m.preferred_signer.is_empty()
                || v.manifest.signer.sha256.is_empty()
                || v.manifest.signer.sha256.contains(&m.preferred_signer)
        })
        .max_by_key(|v| v.manifest.version_code)?;
    let web =
        |u: String| if u.starts_with("https://") || u.starts_with("http://") { u } else { String::new() };
    let pic = |n: &str| if safe(n) { format!("{}{n}", repo.url) } else { String::new() };
    let mut warn: Vec<String> = v.anti_features.into_keys().collect();
    warn.sort();
    Some(Apk {
        id: id.into(),
        repo: repo.id.into(),
        name: Some(cut(english(&m.name).trim(), 80)).filter(|n| !n.is_empty()).unwrap_or_else(|| id.into()),
        summary: cut(english(&m.summary).trim(), 160),
        text: cut(&crate::catalog::plain(&english(&m.description).replace('\n', "<br>")), 4000),
        icon: pic(&english(&m.icon).name),
        cats: m.categories,
        license: cut(&m.license, 60),
        dev: cut(&m.author_name, 80),
        home: web(m.web_site),
        code: web(m.source_code),
        version: cut(&v.manifest.version_name, 40),
        number: v.manifest.version_code,
        file: format!("{}{}", repo.url, v.file.name),
        sha256: v.file.sha256.to_lowercase(),
        size: v.file.size,
        shots: m
            .screenshots
            .get("phone")
            .map(|s| english(s).iter().map(|f| pic(&f.name)).filter(|p| !p.is_empty()).take(6).collect())
            .unwrap_or_default(),
        updated: m.last_updated,
        notes: cut(english(&v.whats_new).trim(), 1500),
        warn,
    })
}

/// Walks through the packages one at a time, so the whole list never sits in memory.
struct Packages<'a>(&'a Repo);
impl<'de> DeserializeSeed<'de> for Packages<'_> {
    type Value = Vec<Apk>;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Vec<Apk>, D::Error> {
        d.deserialize_map(self)
    }
}
impl<'de> Visitor<'de> for Packages<'_> {
    type Value = Vec<Apk>;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a list of packages")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Vec<Apk>, A::Error> {
        let mut out = vec![];
        while let Some((id, e)) = m.next_entry::<String, Entry>()? {
            out.extend(slim(&id, self.0, e));
        }
        Ok(out)
    }
}
struct Index<'a>(&'a Repo);
impl<'de> DeserializeSeed<'de> for Index<'_> {
    type Value = Vec<Apk>;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Vec<Apk>, D::Error> {
        d.deserialize_map(self)
    }
}
impl<'de> Visitor<'de> for Index<'_> {
    type Value = Vec<Apk>;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("an F-Droid index")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Vec<Apk>, A::Error> {
        let mut out = vec![];
        while let Some(k) = m.next_key::<String>()? {
            if k == "packages" {
                out = m.next_value_seed(Packages(self.0))?;
            } else {
                m.next_value::<IgnoredAny>()?;
            }
        }
        Ok(out)
    }
}

pub fn read_index(r: impl Read, repo: &Repo) -> Result<Vec<Apk>, Error> {
    let mut d = serde_json::Deserializer::from_reader(BufReader::with_capacity(1 << 18, r));
    Index(repo).deserialize(&mut d).map_err(|e| Error::Unreadable(e.to_string()))
}

#[derive(Serialize, Deserialize)]
struct Saved {
    stamp: i64,
    apps: Vec<Apk>,
}

fn saved_at(dir: &Path, repo: &Repo) -> PathBuf {
    dir.join(format!("android-{}.json", repo.id))
}

/// Everything saved from the last look, both catalogs together. F-Droid's own copy wins.
pub fn load(dir: &Path) -> Vec<Apk> {
    let mut seen = std::collections::HashSet::new();
    let all = REPOS
        .iter()
        .filter_map(|r| std::fs::read(saved_at(dir, r)).ok())
        .filter_map(|b| serde_json::from_slice::<Saved>(&b).ok());
    all.flat_map(|s| s.apps).filter(|a| seen.insert(a.id.clone())).collect()
}

/// Gets the lists again when they changed. True when there is something new.
pub fn refresh(r: &dyn Runner, dir: &Path, tell: Tell, stop: &AtomicBool) -> Result<bool, Error> {
    std::fs::create_dir_all(dir).map_err(|e| Error::Failed(e.to_string()))?;
    let (mut new, mut trouble) = (false, None);
    for repo in REPOS {
        match one(r, dir, repo, tell, stop) {
            Ok(n) => new |= n,
            Err(Error::Stopped) => return Err(Error::Stopped),
            Err(e) => trouble = Some(e),
        }
    }
    match trouble {
        Some(e) if !new && load(dir).is_empty() => Err(e),
        _ => Ok(new),
    }
}

fn one(r: &dyn Runner, dir: &Path, repo: &Repo, tell: Tell, stop: &AtomicBool) -> Result<bool, Error> {
    let bad = |m: &str| Error::Unreadable(m.into());
    let e: Value = serde_json::from_str(&r.fetch(&format!("{}/entry.json", repo.url), None)?)
        .map_err(|e| Error::Unreadable(e.to_string()))?;
    let stamp = e["timestamp"].as_i64().ok_or_else(|| bad("the catalog has no date"))?;
    let have = std::fs::read(saved_at(dir, repo))
        .ok()
        .and_then(|b| serde_json::from_slice::<Saved>(&b).ok())
        .map(|s| s.stamp);
    // An older list than the one here would hide updates, so it is never taken.
    if have.is_some_and(|h| h >= stamp) {
        return Ok(false);
    }
    let (name, want) =
        (e["index"]["name"].as_str().unwrap_or(""), e["index"]["sha256"].as_str().unwrap_or(""));
    if !safe(name) || want.len() != 64 {
        return Err(bad("the catalog's first page is damaged"));
    }
    let tmp = dir.join(format!("android-{}.part", repo.id));
    let mut say = |mut p: crate::run::Progress| {
        p.step = format!("Getting {}'s list", repo.name);
        tell(p)
    };
    let done = r.download(&format!("{}{name}", repo.url), &tmp, &mut say, stop).and_then(|got| {
        if !got.eq_ignore_ascii_case(want) {
            return Err(Error::Failed(format!("{}'s list arrived damaged. Try again.", repo.name)));
        }
        let apps = read_index(std::fs::File::open(&tmp).map_err(|e| Error::Failed(e.to_string()))?, repo)?;
        let to = saved_at(dir, repo);
        let next = to.with_extension("new");
        std::fs::write(&next, serde_json::to_vec(&Saved { stamp, apps }).unwrap_or_default())
            .and_then(|_| std::fs::rename(&next, &to))
            .map_err(|e| Error::Failed(e.to_string()))
    });
    let _ = std::fs::remove_file(&tmp);
    done.map(|_| true)
}

fn game(a: &Apk) -> bool {
    a.cats.iter().any(|c| c.contains("Game"))
}

pub fn package(a: &Apk) -> Package {
    Package {
        source: "fdroid".into(),
        id: a.id.clone(),
        name: a.name.clone(),
        summary: a.summary.clone(),
        version: a.version.clone(),
        origin: a.repo.clone(),
        what: "android".into(),
        icon: a.icon.clone(),
        ..Default::default()
    }
}

/// F-Droid has about ninety small categories. These are the ones people look for.
pub const GROUPS: &[(&str, &[&str])] = &[
    ("Games", &["Game"]),
    ("Internet", &["Browser", "Internet", "Download", "News", "Forum", "Email", "Podcast"]),
    ("Messages", &["Messaging", "Contact", "Social Network", "Voice & Video Chat", "AI Chat"]),
    (
        "Music and video",
        &["Media Player", "Music", "Multimedia", "Video", "Radio", "Lyrics", "Audiobook", "Podcast"],
    ),
    ("Photos and drawing", &["Gallery", "Camera", "Draw", "Graphics", "Wallpaper"]),
    (
        "Reading and learning",
        &["Reader", "Reading", "Science & Education", "Translation", "Dictionary", "Recipe"],
    ),
    (
        "Writing and planning",
        &[
            "Note",
            "Writing",
            "Task",
            "Calendar & Agenda",
            "Office",
            "Clipboard",
            "Bookmark",
            "Alarm Clock",
            "Clock",
            "Timer",
        ],
    ),
    ("Money and shopping", &["Finance", "Money", "Market & Price", "Shopping", "Wallet"]),
    ("Maps and travel", &["Navigation", "Map", "Public Transport", "Travel", "Weather", "Location"]),
    ("Health", &["Health", "Workout", "Sports", "Diet", "Habit", "Medit", "Mental"]),
    ("Security", &["Security", "Password", "2FA", "Authenticator", "VPN", "Firewall", "Encryption", "DNS"]),
    (
        "Tools",
        &[
            "System",
            "File",
            "Launcher",
            "Theming",
            "Icon Pack",
            "Keyboard",
            "Calculator",
            "Connectivity",
            "Phone & SMS",
            "Battery",
            "Development",
            "Emulator",
            "Code",
        ],
    ),
];

pub fn group(a: &Apk) -> &'static str {
    GROUPS
        .iter()
        .find(|(_, w)| a.cats.iter().any(|c| w.iter().any(|w| c.contains(w))))
        .map_or("Other", |g| g.0)
}

/// Newest first, in the order of the groups. `n` of each, or everything of one group.
pub fn browse(apps: &[Apk], one: &str, n: usize) -> Value {
    let mut by: HashMap<&str, Vec<&Apk>> = HashMap::new();
    for a in apps {
        by.entry(group(a)).or_default().push(a);
    }
    let names = GROUPS.iter().map(|g| g.0).chain(["Other"]).filter(|g| one.is_empty() || *g == one);
    let l = names.filter_map(|g| {
        let mut l = by.remove(g)?;
        l.sort_by_key(|a| std::cmp::Reverse(a.updated));
        let all = l.len();
        // The big list leads with apps that have pictures: they are the ones someone looks after.
        l.sort_by_key(|a| a.shots.is_empty() || a.icon.is_empty());
        Some(json!({ "group": g, "all": all, "apps": l.into_iter().take(if one.is_empty() { n } else { usize::MAX }).map(package).collect::<Vec<_>>() }))
    });
    json!(l.collect::<Vec<_>>())
}

pub fn search(apps: &[Apk], q: &str) -> Vec<Package> {
    let q = q.to_lowercase();
    let words: Vec<&str> = q.split_whitespace().filter(|w| *w != "android").collect();
    if words.is_empty() {
        return vec![];
    }
    let mut l: Vec<(u8, &Apk)> = apps
        .iter()
        .filter_map(|a| {
            let (n, all) = (
                a.name.to_lowercase(),
                format!("{} {} {} {}", a.name, a.summary, a.id, a.cats.join(" ")).to_lowercase(),
            );
            words.iter().all(|w| all.contains(w)).then_some((
                if n == q {
                    0
                } else if n.starts_with(&q) {
                    1
                } else if words.iter().all(|w| n.contains(w)) {
                    2
                } else {
                    3
                },
                a,
            ))
        })
        .collect();
    l.sort_by_key(|(r, a)| (*r, std::cmp::Reverse(a.updated)));
    l.into_iter().take(150).map(|x| package(x.1)).collect()
}

pub fn details(a: &Apk) -> Value {
    json!({
        "name": a.name, "summary": a.summary, "text": a.text, "dev": a.dev, "icon": a.icon, "version": a.version, "license": a.license, "foss": true, "home": a.home, "code": a.code,
        "download": a.size, "updated": a.updated / 1000, "shots": a.shots.iter().map(|u| json!({ "url": u })).collect::<Vec<_>>(), "warn": a.warn, "game": game(a),
        "releases": [{ "version": a.version, "time": a.updated / 1000, "text": a.notes }], "source": "fdroid", "id": a.id, "type": "android",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(code: u64, cpu: &str, sdk: u32, signer: &str, more: &str) -> String {
        format!(
            r#""{code}{signer}":{{"file":{{"name":"/p_{code}.apk","sha256":"{}","size":9}},"manifest":{{"nativecode":[{cpu}],"versionName":"1.{code}","versionCode":{code},"usesSdk":{{"minSdkVersion":{sdk}}},"signer":{{"sha256":["{signer}"]}}}}{more}}}"#,
            "a".repeat(64)
        )
    }
    fn index(id: &str, v: &[String]) -> String {
        format!(
            r#"{{"repo":{{"name":{{"en-US":"R"}},"address":"x"}},"packages":{{"{id}":{{"metadata":{{"name":{{"de":"Farbe","en-US":"Pigment"}},"summary":{{"en-US":"Paint"}},"description":{{"en-US":"One\nTwo <b>x</b>"}},"categories":["Draw"],"icon":{{"en-US":{{"name":"/p/icon.png"}}}},"webSite":"javascript:x","preferredSigner":"s1","unknown":[1]}},"versions":{{{}}}}}}}}}"#,
            v.join(",")
        )
    }

    #[test]
    fn keeps_the_newest_version_that_runs_here() {
        let mine = format!("\"{}\"", processors()[0]);
        let l = [
            version(1, "", 21, "s1", ""),
            version(2, &mine, 21, "s1", ""),
            version(3, "\"mips\"", 21, "s1", ""),
            version(4, "", 99, "s1", ""),
            version(5, "", 21, "s2", ""),
            version(6, "", 21, "s1", r#","releaseChannels":["Beta"]"#),
        ];
        let a = read_index(index("org.example.pigment", &l).as_bytes(), &REPOS[0]).unwrap();
        assert_eq!(
            (a.len(), a[0].number, a[0].name.as_str(), a[0].version.as_str()),
            (1, 2, "Pigment", "1.2")
        );
        assert_eq!(
            (a[0].icon.as_str(), a[0].home.as_str(), a[0].text.as_str()),
            ("https://f-droid.org/repo/p/icon.png", "", "One\nTwo x")
        );
        assert_eq!(group(&a[0]), "Photos and drawing");
        assert!(read_index(
            index("org.example.pigment", &[version(3, "\"mips\"", 21, "s1", "")]).as_bytes(),
            &REPOS[0]
        )
        .unwrap()
        .is_empty());
        assert!(read_index(index("--bad", &[version(1, "", 21, "s1", "")]).as_bytes(), &REPOS[0])
            .unwrap()
            .is_empty());
        assert!(read_index("{\"packages\":".as_bytes(), &REPOS[0]).is_err());
    }

    #[test]
    fn finds_apps_by_every_word() {
        let mk = |id: &str, n: &str, s: &str| Apk {
            id: id.into(),
            name: n.into(),
            summary: s.into(),
            ..Default::default()
        };
        let l = [
            mk("a", "Sky Notes", "Write"),
            mk("b", "Notes", "Write things"),
            mk("c", "Other", "Take notes under the sky"),
        ];
        assert_eq!(search(&l, "notes").iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "a", "c"]);
        assert_eq!(search(&l, "sky notes").len(), 2);
        assert!(search(&l, "android").is_empty());
    }
}
