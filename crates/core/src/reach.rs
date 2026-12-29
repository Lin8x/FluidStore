//! What an app can reach on this device, how well it is held back, and where it comes from. Only what the
//! system or the source really says: what nobody knows is left out, never guessed.
use crate::fdroid::Apk;
use crate::phone::Installed;
use serde_json::{json, Map, Value};

const YES: &str = "yes";
/// The system asks the person each time, or once.
const ASK: &str = "ask";
const NO: &str = "no";

/// Everything the page has words for.
const ALL: &[&str] = &[
    "camera",
    "mic",
    "location",
    "contacts",
    "calendar",
    "sms",
    "calls",
    "health",
    "screen",
    "keys",
    "home",
    "docs",
    "picked",
    "removable",
    "net",
    "lan",
    "bt",
    "apps",
    "overlay",
    "installs",
    "notify",
    "auto",
    "gpu",
    "devices",
    "escape",
    "root",
];
/// Only Android has these.
const PHONE: &[&str] = &["calendar", "sms", "calls", "health", "apps", "overlay", "installs"];

#[derive(Default)]
struct Reach(Map<String, Value>);
impl Reach {
    /// A stronger answer replaces a weaker one, never the other way round.
    fn put(&mut self, key: &str, state: &str, raw: &str) {
        let n = |s: &str| [NO, ASK, YES].iter().position(|x| *x == s).unwrap_or(0);
        if self.0.get(key).is_none_or(|v| n(v[0].as_str().unwrap_or(NO)) < n(state)) {
            self.0.insert(key.into(), json!([state, raw]));
        }
    }
    fn rest(mut self, phone: bool) -> Value {
        for k in ALL.iter().filter(|k| phone || !PHONE.contains(k)) {
            self.put(k, NO, "");
        }
        Value::Object(self.0)
    }
}

/// Flatpak's own words, from the installed app or from Flathub's page about it.
#[derive(Default, Debug)]
pub struct Context(Vec<(String, Vec<String>)>);
impl Context {
    fn list(&self, k: &str) -> &[String] {
        self.0.iter().find(|x| x.0 == k).map_or(&[], |x| &x.1)
    }
    fn has(&self, k: &str, w: &str) -> bool {
        self.list(k).iter().any(|x| x.split(':').next() == Some(w))
    }
    /// `flatpak info --show-permissions`
    pub fn installed(out: &str) -> Context {
        let (mut l, mut part) = (vec![], "");
        for x in out.lines().map(str::trim) {
            if x.starts_with('[') {
                part = x;
            } else if let Some((k, v)) = x.split_once('=') {
                match part {
                    "[Context]" => l.push((
                        k.into(),
                        v.split(';')
                            .filter(|x| !x.is_empty() && !x.starts_with('!'))
                            .map(Into::into)
                            .collect(),
                    )),
                    "[Session Bus Policy]" | "[System Bus Policy]" if v == "talk" || v == "own" => {
                        l.push(("bus".into(), vec![k.into()]))
                    }
                    _ => {}
                }
            }
        }
        Context::one_bus(l)
    }
    /// The permissions on Flathub.
    pub fn flathub(p: &Value) -> Context {
        let words = |v: &Value| {
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(String::from))
                .collect::<Vec<_>>()
        };
        let mut l: Vec<_> = ["shared", "sockets", "devices", "filesystems", "features"]
            .iter()
            .map(|k| (k.to_string(), words(&p[*k])))
            .collect();
        for b in ["session-bus", "system-bus"] {
            l.push(("bus".into(), [words(&p[b]["talk"]), words(&p[b]["own"])].concat()));
        }
        Context::one_bus(l)
    }
    fn one_bus(l: Vec<(String, Vec<String>)>) -> Context {
        let (bus, mut l): (Vec<_>, Vec<_>) = l.into_iter().partition(|x| x.0 == "bus");
        l.push(("bus".into(), bus.into_iter().flat_map(|x| x.1).collect()));
        Context(l)
    }
}

pub fn flatpak(c: &Context) -> Value {
    let mut r = Reach::default();
    if c.has("shared", "network") {
        r.put("net", YES, "--share=network");
        r.put("lan", YES, "--share=network");
    }
    let mut files: Vec<Value> = vec![];
    for f in c.list("filesystems") {
        let (path, how) = f.split_once(':').unwrap_or((f, ""));
        let raw = format!("--filesystem={f}");
        match path {
            "home" | "host" | "~" | "/home" | "/" => {
                r.put("home", YES, &raw);
                r.put("docs", YES, &raw);
                if path != "home" && path != "~" {
                    r.put("removable", YES, &raw);
                }
            }
            p if [
                "xdg-documents",
                "xdg-pictures",
                "xdg-music",
                "xdg-videos",
                "xdg-download",
                "xdg-desktop",
            ]
            .iter()
            .any(|x| p.starts_with(x)) =>
            {
                r.put("docs", YES, &raw)
            }
            p if ["/media", "/run/media", "/mnt"].iter().any(|x| p.starts_with(x)) => {
                r.put("removable", YES, &raw)
            }
            _ => {}
        }
        if !path.starts_with("xdg-run") && !path.starts_with("/run/") && !path.starts_with("xdg-config") {
            files.push(json!([path, if how == "ro" { "Read" } else { "Read and change" }]));
        }
    }
    if c.has("sockets", "pulseaudio") {
        r.put("mic", YES, "--socket=pulseaudio");
    }
    if c.has("sockets", "x11") {
        r.put("screen", YES, "--socket=x11");
        r.put("keys", YES, "--socket=x11");
    }
    if c.has("devices", "all") {
        r.put("camera", YES, "--device=all");
        r.put("devices", YES, "--device=all");
        r.put("gpu", YES, "--device=all");
    }
    if c.has("devices", "dri") {
        r.put("gpu", YES, "--device=dri");
    }
    if c.has("features", "bluetooth") {
        r.put("bt", YES, "--allow=bluetooth");
    }
    for b in c.list("bus") {
        let raw = format!("--talk-name={b}");
        match b.as_str() {
            "org.freedesktop.Flatpak" | "org.freedesktop.Flatpak.*" => r.put("escape", YES, &raw),
            "org.bluez" | "org.bluez.*" => r.put("bt", YES, &raw),
            b if b.starts_with("org.gnome.evolution.dataserver") => r.put("contacts", YES, &raw),
            b if b.starts_with("org.freedesktop.GeoClue2") => r.put("location", YES, &raw),
            _ => {}
        }
    }
    // Every Flatpak may ask for these through the desktop, which shows a window first.
    r.put("picked", YES, "org.freedesktop.portal.FileChooser");
    r.put("notify", YES, "org.freedesktop.portal.Notification");
    for (k, p) in
        [("camera", "Camera"), ("location", "Location"), ("screen", "ScreenCast"), ("auto", "Background")]
    {
        r.put(k, ASK, &format!("org.freedesktop.portal.{p}"));
    }
    json!({ "box": "flatpak", "perms": r.rest(false), "files": files })
}

/// What one of Snap's plugs opens up.
fn plug(name: &str) -> &'static [&'static str] {
    match name {
        "network" => &["net", "lan"],
        "camera" => &["camera"],
        "audio-record" | "pulseaudio" | "alsa" => &["mic"],
        "location-observe" | "location-control" => &["location"],
        "contacts-service" => &["contacts"],
        "home" => &["home", "docs"],
        "removable-media" => &["removable"],
        "x11" | "unity7" => &["screen", "keys"],
        "bluez" | "bluetooth-control" => &["bt"],
        "opengl" => &["gpu"],
        "raw-usb" | "block-devices" | "hidraw" => &["devices"],
        "desktop" => &["picked", "notify"],
        "snapd-control" | "docker" | "docker-support" => &["escape"],
        _ => &[],
    }
}

/// `snap connections <name>`: a dash in the third column means it is switched off.
pub fn snap(out: &str, classic: bool) -> Value {
    if classic {
        let mut v = free(true);
        v["box"] = json!("classic");
        return v;
    }
    let mut r = Reach::default();
    for l in out.lines().skip(1) {
        let c: Vec<&str> = l.split_whitespace().collect();
        let [name, to, slot, ..] = c[..] else { continue };
        if to == "-" {
            continue;
        }
        let name = name.split('[').next().unwrap_or(name);
        for k in plug(name) {
            // Wanted, but not connected: the words stay, so the page can say so.
            r.put(k, if slot == "-" { NO } else { YES }, name);
        }
    }
    json!({ "box": "snap", "perms": r.rest(false) })
}

/// Before a snap is here: what its `snap.yaml` asks for. Snap connects the usual plugs by itself. For the
/// others the store or the person decides, so those stay a "maybe".
pub fn snap_wants(yaml: &str) -> Value {
    let auto = ["network", "home", "x11", "unity7", "opengl", "desktop"];
    let mut r = Reach::default();
    // How far in the "plugs:" line is, and how far in its own names are.
    let (mut at, mut names): (Option<usize>, Option<usize>) = (None, None);
    let mut add = |w: &str| {
        let w = w.trim().trim_matches(['"', '\'']);
        for k in plug(w) {
            r.put(k, if auto.contains(&w) { YES } else { ASK }, w);
        }
    };
    for l in yaml.lines().filter(|l| !l.trim().is_empty()) {
        let (t, far) = (l.trim(), l.len() - l.trim_start().len());
        if let Some(rest) = t.strip_prefix("plugs:") {
            (at, names) = (Some(far), None);
            rest.trim().trim_matches(['[', ']']).split(',').for_each(&mut add);
            continue;
        }
        let Some(n) = at else { continue };
        if far < n || (far == n && !t.starts_with("- ")) {
            at = None;
        } else if let Some(w) = t.strip_prefix("- ") {
            add(w);
        } else if *names.get_or_insert(far) == far {
            // "camera:", or "my-name: camera"
            let (k, v) = t.split_once(':').unwrap_or((t, ""));
            add(if v.trim().is_empty() { k } else { v });
        } else if let Some(w) = t.strip_prefix("interface:") {
            add(w);
        }
    }
    json!({ "box": "snap", "perms": r.rest(false) })
}

/// No box around it: it can do whatever the person can. `root` when its install steps run as administrator.
pub fn free(root: bool) -> Value {
    let mut r = Reach::default();
    for k in ALL.iter().filter(|k| !PHONE.contains(k) && **k != "root") {
        r.put(k, YES, "");
    }
    if root {
        r.put("root", YES, "");
    }
    json!({ "box": "", "perms": r.rest(false) })
}

/// Android's name for a permission: our word, and whether Android asks before it is used.
fn word(p: &str) -> Option<(&'static str, bool)> {
    Some(match p.strip_prefix("android.permission.")? {
        "CAMERA" => ("camera", true),
        "RECORD_AUDIO" => ("mic", true),
        "ACCESS_FINE_LOCATION" | "ACCESS_COARSE_LOCATION" | "ACCESS_BACKGROUND_LOCATION" => {
            ("location", true)
        }
        "READ_CONTACTS" | "WRITE_CONTACTS" => ("contacts", true),
        "READ_CALENDAR" | "WRITE_CALENDAR" => ("calendar", true),
        "READ_SMS" | "SEND_SMS" | "RECEIVE_SMS" => ("sms", true),
        "READ_CALL_LOG" | "WRITE_CALL_LOG" | "CALL_PHONE" | "READ_PHONE_STATE" | "READ_PHONE_NUMBERS" => {
            ("calls", true)
        }
        "BODY_SENSORS" | "ACTIVITY_RECOGNITION" => ("health", true),
        "MANAGE_EXTERNAL_STORAGE" => ("home", true),
        "READ_EXTERNAL_STORAGE"
        | "WRITE_EXTERNAL_STORAGE"
        | "READ_MEDIA_IMAGES"
        | "READ_MEDIA_VIDEO"
        | "READ_MEDIA_AUDIO" => ("docs", true),
        "INTERNET" => ("net", false),
        "NEARBY_WIFI_DEVICES" | "ACCESS_LOCAL_NETWORK" => ("lan", true),
        "BLUETOOTH_CONNECT" | "BLUETOOTH_SCAN" => ("bt", true),
        "BLUETOOTH" => ("bt", false),
        "POST_NOTIFICATIONS" => ("notify", true),
        "RECEIVE_BOOT_COMPLETED" => ("auto", false),
        "QUERY_ALL_PACKAGES" => ("apps", false),
        "SYSTEM_ALERT_WINDOW" => ("overlay", true),
        "REQUEST_INSTALL_PACKAGES" => ("installs", true),
        _ => return None,
    })
}

/// What an app asks Android for. `have` is the installed copy, which also says what was allowed.
pub fn android(asks: &[String], have: Option<&Installed>) -> Value {
    let mut r = Reach::default();
    for p in asks {
        let Some((k, question)) = word(p) else { continue };
        // Android keeps these behind a switch in its settings and doesn't say how it stands.
        let switch = ["home", "overlay", "installs"].contains(&k);
        let on = !question || (!switch && have.is_some_and(|h| h.granted.iter().any(|g| g == p)));
        r.put(k, if on { YES } else { ASK }, p);
    }
    r.put("picked", YES, "");
    json!({ "box": "android", "perms": r.rest(true) })
}

type Fact = (bool, String, String);
pub fn fact(ok: bool, t: &str, d: impl Into<String>) -> Fact {
    (ok, t.into(), d.into())
}

/// A certificate's fingerprint the way Android and F-Droid show it.
fn print(s: &str) -> String {
    let b: Vec<String> = s.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).to_uppercase()).collect();
    b.join(":")
}

/// How well an Android app is protected, and who stands behind it.
pub fn android_facts(
    a: Option<&Apk>,
    have: Option<&Installed>,
    repo: &str,
    sdk: u32,
) -> (Vec<Fact>, Vec<(String, String)>) {
    let (mut l, mut from) = (
        vec![fact(
            true,
            "Runs in Android's box",
            "Every app is kept apart from the others and from the system",
        )],
        vec![],
    );
    let target = have.map(|h| h.target).filter(|t| *t > 0).or(a.map(|a| a.target)).unwrap_or(0);
    if target > 0 {
        // Google Play takes nothing that is more than about two versions behind.
        let old = target + 3 < sdk;
        l.push(fact(!old, if old { "Made for an older Android" } else { "Made for a recent Android" }, if old { format!("It targets level {target} and your Android is {sdk}, so newer protections are off for it") } else { format!("It targets level {target}") }));
    }
    let signer = have
        .map(|h| h.signer.as_str())
        .filter(|s| !s.is_empty())
        .or(a.map(|a| a.signer.as_str()))
        .unwrap_or("");
    match (a, have) {
        (Some(a), Some(h)) if !a.signer.is_empty() && !h.signer.is_empty() => {
            let same = a.signer == h.signer;
            l.push(fact(
                same,
                if same {
                    "Your copy is signed by the same maker"
                } else {
                    "Your copy is signed by someone else"
                },
                if same {
                    format!("Its key matches the one {repo} lists")
                } else {
                    format!("Its key isn't the one {repo} lists, so updates from there can't be installed")
                },
            ));
        }
        _ if !signer.is_empty() => {
            l.push(fact(true, "It is signed", "Android only takes updates that are signed with the same key"))
        }
        _ => {}
    }
    if let Some(a) = a {
        l.push(fact(
            true,
            "The download is checked",
            format!("FluidStore compares it with the fingerprint {repo} lists before it installs anything"),
        ));
        if a.repo == "fdroid" {
            l.push(fact(
                true,
                "Built from its source code",
                "F-Droid builds the app itself, so what you get matches the published code",
            ));
        }
        from.extend([
            ("Maker".into(), a.dev.clone()),
            ("Catalog".into(), repo.into()),
            ("License".into(), a.license.clone()),
            ("Source code".into(), a.code.clone()),
        ]);
    }
    if !signer.is_empty() {
        from.push(("Signing key (SHA-256)".into(), print(signer)));
    }
    (l, from)
}

/// Puts the parts together the way the page reads them.
pub fn page(mut v: Value, facts: Vec<Fact>, from: Vec<(String, String)>) -> Value {
    v["safe"] = json!(facts);
    v["from"] = json!(from.into_iter().filter(|x| !x.1.is_empty()).collect::<Vec<_>>());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at<'a>(v: &'a Value, k: &str) -> &'a str {
        v["perms"][k][0].as_str().unwrap()
    }

    #[test]
    fn a_flatpak_reaches_what_it_lists() {
        let v = flatpak(&Context::installed("[Context]\nshared=network;ipc;\nsockets=wayland;pulseaudio;!x11;\nfilesystems=xdg-documents:ro;/media;\ndevices=dri;\n\n[Session Bus Policy]\norg.freedesktop.Flatpak=talk\norg.bluez=none\n"));
        for (k, s) in [
            ("net", YES),
            ("mic", YES),
            ("docs", YES),
            ("removable", YES),
            ("gpu", YES),
            ("escape", YES),
            ("picked", YES),
            ("camera", ASK),
            ("screen", ASK),
            ("keys", NO),
            ("home", NO),
            ("bt", NO),
            ("devices", NO),
        ] {
            assert_eq!(at(&v, k), s, "{k}");
        }
        assert_eq!(v["files"][0], json!(["xdg-documents", "Read"]));
        assert!(v["perms"].get("sms").is_none());
    }

    #[test]
    fn flathub_says_the_same_before_it_is_installed() {
        let v = flatpak(&Context::flathub(
            &json!({ "shared": ["network"], "sockets": ["x11"], "devices": ["all"], "filesystems": ["host"], "session-bus": { "talk": ["org.freedesktop.Flatpak"], "own": [] } }),
        ));
        for k in ["net", "keys", "screen", "camera", "devices", "home", "removable", "escape"] {
            assert_eq!(at(&v, k), YES, "{k}");
        }
        assert_eq!(at(&v, "mic"), NO);
    }

    #[test]
    fn a_snap_reaches_what_is_connected() {
        let out = "Interface  Plug  Slot  Notes\ncamera  x:camera  -  -\naudio-record  x:audio-record  :audio-record  -\nhome  x:home  :home  -\ncontent[gtk]  x:gtk  gtk:gtk  -\nmpris  -  x:mpris  -\n";
        let v = snap(out, false);
        assert_eq!([at(&v, "camera"), at(&v, "mic"), at(&v, "home"), at(&v, "net")], [NO, YES, YES, NO]);
        assert_eq!(v["perms"]["camera"][1], "camera", "it wants it, but it isn't connected");
        let c = snap(out, true);
        assert_eq!((c["box"].as_str().unwrap(), at(&c, "camera")), ("classic", YES));
    }

    #[test]
    fn a_snap_says_what_it_wants_before_it_is_here() {
        let y = "name: x\ndescription: |\n  Uses plugs: camera\napps:\n  x:\n    plugs:\n    - network\n    - audio-record\n    slots:\n    - docker\n  y:\n    plugs: [home, 'bluez']\nplugs:\n  usb:\n    interface: raw-usb\n    target: camera\nslots:\n  camera:\n";
        let v = snap_wants(y);
        assert_eq!([at(&v, "net"), at(&v, "home"), at(&v, "mic"), at(&v, "bt")], [YES, YES, ASK, ASK]);
        assert_eq!([at(&v, "devices"), at(&v, "camera"), at(&v, "escape")], [ASK, NO, NO]);
    }

    #[test]
    fn android_says_what_was_allowed() {
        let p = |s: &str| format!("android.permission.{s}");
        let asks = [
            p("CAMERA"),
            p("INTERNET"),
            p("RECORD_AUDIO"),
            p("MANAGE_EXTERNAL_STORAGE"),
            "com.example.OWN".into(),
        ];
        let have = Installed {
            granted: vec![p("CAMERA"), p("INTERNET"), p("MANAGE_EXTERNAL_STORAGE")],
            ..Default::default()
        };
        let v = android(&asks, Some(&have));
        assert_eq!(
            [at(&v, "camera"), at(&v, "mic"), at(&v, "net"), at(&v, "home"), at(&v, "sms")],
            [YES, ASK, YES, ASK, NO]
        );
        // Before it is installed nothing has been allowed yet, but the internet never asks.
        let v = android(&asks, None);
        assert_eq!([at(&v, "camera"), at(&v, "net")], [ASK, YES]);
    }

    #[test]
    fn a_copy_from_another_maker_is_pointed_out() {
        let a = Apk { repo: "fdroid".into(), signer: "ab".into(), target: 35, ..Default::default() };
        let h = Installed { signer: "cd".into(), target: 28, ..Default::default() };
        let (l, from) = android_facts(Some(&a), Some(&h), "F-Droid", 36);
        assert!(
            l.iter().any(|f| !f.0 && f.1.contains("someone else"))
                && l.iter().any(|f| !f.0 && f.1.contains("older Android"))
        );
        assert!(from.contains(&("Signing key (SHA-256)".into(), "CD".into())));
        let (l, _) = android_facts(Some(&a), None, "F-Droid", 36);
        assert!(l.iter().all(|f| f.0));
    }
}
