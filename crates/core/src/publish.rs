//! Publishing someone's own apps to stores. FluidStore writes the packaging files and a workflow into a
//! project on GitHub, keeps the keys there as secrets, and reads back what happened. The sending itself
//! runs on GitHub, so it works from any device, a phone too.
use crate::assets::{self, Arch, Asset, Os};
use crate::github;
use crate::run::{Reply, Runner};
use crate::source::Error;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::time::Duration;

const FLOW: &str = "fluidstore-publish.yml";
const STORE_FLOW: &str = "fluidstore-store.yml";
/// The project that holds someone's own Android store. It is only ever used for that.
const STORE: &str = "android-store";
/// Stores that GitHub can send to, with the secret each one needs.
const SENDS: &[(&str, &str)] = &[
    ("snap", "SNAPCRAFT_STORE_CREDENTIALS"),
    ("aur", "AUR_SSH_KEY"),
    ("winget", "WINGET_TOKEN"),
    ("choco", "CHOCO_API_KEY"),
    ("play", "PLAY_KEY"),
    ("own", "STORE_PASS"),
];

fn fail<T>(m: impl Into<String>) -> Result<T, Error> {
    Err(Error::Failed(m.into()))
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// Turns GitHub's refusals into something a person can act on.
fn good(r: Reply, what: &str) -> Result<Value, Error> {
    let why = text(&r.body, "message").to_string();
    match r.status {
        200..=299 => Ok(r.body),
        401 => fail("GitHub didn't accept your token. Connect GitHub again in Settings."),
        403 | 429 if why.contains("rate limit") => fail("GitHub needs a break. Try again in a few minutes."),
        403 | 404 => fail(format!("GitHub doesn't let FluidStore {what}. The token in Settings, GitHub, needs the permissions \"repo\" and \"workflow\".")),
        409 | 422 => fail(format!("GitHub couldn't {what}: {why}")),
        s => fail(format!("GitHub couldn't {what} ({s}). Try again later.")),
    }
}

fn get(r: &dyn Runner, path: &str, what: &str) -> Result<Value, Error> {
    good(r.api("GET", path, None)?, what)
}

/// Known stores out of a list.
fn stores(v: &Value) -> Vec<String> {
    let l = v.as_array().into_iter().flatten().filter_map(|s| s.as_str());
    l.filter(|s| SENDS.iter().any(|x| x.0 == *s)).map(String::from).collect()
}

pub fn call(r: &dyn Runner, dir: Option<PathBuf>, a: &Value) -> Result<Value, Error> {
    match text(a, "do") {
        "projects" => projects(r),
        "look" => look(r, text(a, "repo")),
        "files" => {
            let p = Project::read(a)?;
            let names: Map<String, Value> =
                SENDS.iter().map(|x| (x.0.to_string(), p.called(x.0).into())).collect();
            Ok(json!({ "files": packaging(&p), "names": names, "home": p.home(), "store": p.store_home() }))
        }
        "key" => key(r, &Project::read(a)?, text(a, "store"), text(a, "value")),
        "aurkey" => aur_key(r, &Project::read(a)?),
        "send" => send(r, dir, &Project::read(a)?, a["try"].as_bool().unwrap_or(true)),
        "runs" => runs(r, &Project::read(a)?),
        "where" => Ok(find(r, &Project::read(a)?)),
        "log" => job_log(r, text(a, "home"), a["job"].as_u64().unwrap_or(0)),
        _ => Err(Error::Unsupported),
    }
}

// ---- what someone has ----

fn projects(r: &dyn Runner) -> Result<Value, Error> {
    let l = get(
        r,
        "/user/repos?sort=pushed&per_page=100&affiliation=owner,collaborator,organization_member",
        "list your projects",
    )?;
    Ok(json!(l
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["archived"] != true
            && p["fork"] != true
            && p["private"] != true
            && p["permissions"]["push"] == true)
        .map(|p| json!({ "repo": p["full_name"], "name": p["name"], "about": p["description"] }))
        .collect::<Vec<_>>()))
}

/// Everything the page needs to know about one project.
fn look(r: &dyn Runner, link: &str) -> Result<Value, Error> {
    let Some(repo) = github::repo(link) else {
        return fail("That isn't the address of a project on GitHub.");
    };
    let me = r.api("GET", "/user", None)?;
    let scopes = me.scopes.clone();
    let me = good(me, "say who you are")?;
    let p = r.api("GET", &format!("/repos/{repo}"), None)?;
    if p.status == 404 {
        return fail("There is no such project, or you can't see it.");
    }
    let p = good(p, "read the project")?;
    if p["private"] == true {
        return fail(
            "This project is private, so nobody could download the app. Make it public on GitHub first.",
        );
    }
    let rel = r.api("GET", &format!("/repos/{repo}/releases/latest"), None)?;
    let rel = if rel.status == 404 {
        None
    } else {
        Some(github::read_release(&good(rel, "read the newest release")?.to_string())?)
    };
    let own = p["permissions"]["push"] == true;
    let files = rel.as_ref().map(|r| r.files.clone()).unwrap_or_default();
    let may = scopes.as_ref().is_none_or(|s| {
        let l: Vec<&str> = s.split(',').map(str::trim).collect();
        l.contains(&"repo") && l.contains(&"workflow")
    });
    Ok(json!({
        "repo": p["full_name"], "name": p["name"], "about": p["description"], "own": own, "login": me["login"],
        "license": p["license"]["spdx_id"].as_str().filter(|l| *l != "NOASSERTION"),
        "version": rel.as_ref().map(|r| r.version.clone()), "files": files, "takes": takes(&files), "may": may,
    }))
}

/// The file of a release each kind of store would use.
fn takes(files: &[Asset]) -> Value {
    let end = |e: &str| files.iter().find(|f| f.name.to_lowercase().ends_with(e));
    let linux = assets::pick(files, Os::Linux, Arch::X64, Some("deb"))
        .filter(|f| f.name.to_lowercase().ends_with(".appimage"))
        .or_else(|| {
            // An AppImage carries everything it needs, so it is the safer choice when there are both.
            let only: Vec<Asset> =
                files.iter().filter(|f| f.name.to_lowercase().ends_with(".appimage")).cloned().collect();
            assets::pick(&only, Os::Linux, Arch::X64, None)
                .and_then(|x| files.iter().find(|f| f.name == x.name))
        })
        .or_else(|| {
            assets::pick(files, Os::Linux, Arch::X64, Some("deb")).filter(|f| f.name.ends_with(".deb"))
        });
    let windows = assets::pick(files, Os::Windows, Arch::X64, None).filter(|f| {
        let n = f.name.to_lowercase();
        !n.ends_with(".zip") && !n.contains("portable")
    });
    let n = |f: Option<&Asset>| f.map(|f| f.name.clone());
    json!({ "linux": n(linux), "windows": n(windows), "android": n(assets::pick(files, Os::Android, Arch::Arm64, None)), "bundle": n(end(".aab")), "plasma": n(end(".plasmoid")) })
}

// ---- one project, as the screens describe it ----

pub struct Project {
    repo: String,
    own: bool,
    login: String,
    name: String,
    summary: String,
    license: String,
    version: String,
    app_id: String,
    takes: Value,
    on: Vec<String>,
    edits: Map<String, Value>,
    /// Stores that get new releases by themselves. Only ones that were published before.
    auto: Vec<String>,
}

fn clean(s: &str, most: usize) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(most).collect()
}

impl Project {
    pub fn read(a: &Value) -> Result<Project, Error> {
        let p = &a["project"];
        let repo = github::repo(text(p, "repo"))
            .ok_or_else(|| Error::Failed("That isn't a project on GitHub.".into()))?;
        let login = text(p, "login").to_string();
        if login.is_empty() || !login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return fail("Connect GitHub first, in Settings.");
        }
        let version = text(p, "version").to_string();
        if !version.is_empty() {
            crate::source::check_version(&version)?;
        }
        Ok(Project {
            own: p["own"] == true,
            name: Some(clean(text(p, "name"), 60))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| repo.split('/').nth(1).unwrap_or("app").into()),
            summary: clean(text(p, "summary"), 78),
            license: clean(text(p, "license"), 40),
            app_id: text(p, "app_id")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || "._".contains(*c))
                .collect(),
            takes: p["takes"].clone(),
            on: stores(&p["on"]),
            edits: p["edits"].as_object().cloned().unwrap_or_default(),
            auto: stores(&p["auto"]),
            repo,
            login,
            version,
        })
    }

    /// "Night Lamp" to "night-lamp", the way most stores want names.
    fn slug(&self) -> String {
        let mut s = String::new();
        for c in self.name.chars() {
            if c.is_ascii_alphanumeric() {
                s.push(c.to_ascii_lowercase());
            } else if !s.ends_with('-') && !s.is_empty() {
                s.push('-');
            }
        }
        let s = s.trim_matches('-').to_string();
        if s.is_empty() {
            "app".into()
        } else {
            s
        }
    }

    /// What the app is called in a store.
    fn called(&self, store: &str) -> String {
        let word = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
        match store {
            // For someone else's app, the Snap Store wants the packager's name behind it.
            "snap" if !self.own => format!("{}-{}", self.slug(), self.login.to_lowercase()),
            "aur" => format!("{}-bin", self.slug()),
            "winget" => format!("{}.{}", word(self.repo.split('/').next().unwrap_or("")), word(&self.name)),
            "play" => self.app_id.clone(),
            _ => self.slug(),
        }
    }

    /// The project on GitHub that does the sending. Someone else's project is never touched.
    fn home(&self) -> String {
        if self.own {
            self.repo.clone()
        } else {
            format!("{}/{}-packages", self.login, self.slug())
        }
    }

    fn store_home(&self) -> String {
        format!("{}/{STORE}", self.login)
    }

    fn home_of(&self, store: &str) -> String {
        if store == "own" {
            self.store_home()
        } else {
            self.home()
        }
    }

    /// A file name with the version taken out, so the next release is found too.
    fn pattern(&self, kind: &str) -> Option<String> {
        let n = text(&self.takes, kind);
        if n.is_empty() || n.contains(['*', '?', '[', '\\', '\t', '\n']) {
            return None;
        }
        Some(if self.version.is_empty() { n.into() } else { n.replace(&self.version, "*") })
    }
}

// ---- the packaging files ----

fn quoted(s: &str) -> String {
    json!(s).to_string()
}

/// Safe between single quotes in a shell.
fn shell(s: &str) -> String {
    s.replace('\'', "'\\''")
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The files of every store this app fits, by path: {"snap/snapcraft.yaml": "…"}. What someone changed
/// by hand wins.
fn packaging(p: &Project) -> Map<String, Value> {
    let (sum, url) = (
        if p.summary.is_empty() { p.name.as_str() } else { &p.summary },
        format!("https://github.com/{}", p.repo),
    );
    let lic = if p.license.is_empty() { "Proprietary" } else { p.license.as_str() };
    let owner = p.repo.split('/').next().unwrap_or("");
    let mut o = Map::new();
    if let Some(f) = p.pattern("linux") {
        let image = f.to_lowercase().ends_with(".appimage");
        let ext = f.rsplit('.').next().unwrap_or("AppImage");
        let n = p.called("snap");
        let slug = p.slug();
        let (command, unpack) = if image {
            ("app/AppRun".to_string(), format!("cp \"$CRAFT_PROJECT_DIR/app.{ext}\" app && chmod +x app && ./app --appimage-extract > /dev/null\n      cp -a squashfs-root/. \"$CRAFT_PART_INSTALL/app/\""))
        } else {
            (
                format!("app/usr/bin/{slug}"),
                format!("dpkg-deb -x \"$CRAFT_PROJECT_DIR/app.{ext}\" \"$CRAFT_PART_INSTALL/app\""),
            )
        };
        o.insert("snap/snapcraft.yaml".into(), format!(
"name: {n}
base: core24
version: \"{{{{version}}}}\"
title: {title}
summary: {sum}
description: {sum}
license: {lic}
website: {url}
grade: stable
confinement: strict
platforms:
  amd64:
apps:
  {n}:
    command: {command}
    desktop: app.desktop
    extensions: [gnome]
    plugs: [home, network, network-bind, audio-playback, removable-media]
parts:
  app:
    plugin: nil
    override-build: |
      mkdir -p \"$CRAFT_PART_INSTALL/app\"
      {unpack}
      chmod -R u+rwX,go+rX \"$CRAFT_PART_INSTALL/app\"
      entry=\"$(find \"$CRAFT_PART_INSTALL/app\" -name '*.desktop' | head -1)\"
      picture=\"$(find \"$CRAFT_PART_INSTALL/app\" -name '*.png' -path '*icons*' | sort -V | tail -1)\"
      [ -z \"$picture\" ] || cp -L \"$picture\" \"$CRAFT_PART_INSTALL/icon.png\"
      sed -E 's|^Exec=.*|Exec={n}|; s|^Icon=.*|Icon=${{SNAP}}/icon.png|; /^TryExec=/d' \"$entry\" > \"$CRAFT_PART_INSTALL/app.desktop\"
", title = quoted(&p.name.chars().take(40).collect::<String>()), sum = quoted(sum), lic = quoted(lic)).into());
        let file = format!("{slug}-{{{{pkgver}}}}.{ext}");
        let (open, start) = if image {
            (
                format!("  chmod +x '{file}'\n  './{file}' --appimage-extract > /dev/null"),
                format!("/opt/{slug}/AppRun"),
            )
        } else {
            (format!("  mkdir -p squashfs-root\n  bsdtar -xf '{file}'\n  bsdtar -xf data.tar.* -C squashfs-root"), format!("/opt/{slug}/usr/bin/{slug}"))
        };
        o.insert("aur/PKGBUILD".into(), format!(
"# Maintainer: {me} <{me}@users.noreply.github.com>
pkgname={slug}-bin
pkgver={{{{pkgver}}}}
pkgrel=1
pkgdesc='{sum}'
arch=('x86_64')
url='{url}'
license=('{lic}')
depends=('gtk3' 'zlib' 'hicolor-icon-theme')
provides=('{slug}')
conflicts=('{slug}')
options=('!strip' '!debug')
source=('{file}::{{{{linux_url}}}}')
noextract=('{file}')
sha256sums=('{{{{linux_sha256}}}}')

prepare() {{
{open}
}}

package() {{
  install -d \"$pkgdir/opt/{slug}\" \"$pkgdir/usr/bin\"
  cp -a squashfs-root/. \"$pkgdir/opt/{slug}/\"
  chmod -R u+rwX,go+rX,go-w \"$pkgdir/opt/{slug}\"
  printf '#!/bin/sh\\nexec {start} \"$@\"\\n' > \"$pkgdir/usr/bin/{slug}\"
  chmod 755 \"$pkgdir/usr/bin/{slug}\"
  local entry picture
  entry=\"$(find squashfs-root -name '*.desktop' | head -1)\"
  picture=\"$(find squashfs-root -name '*.png' -path '*icons*' | sort -V | tail -1)\"
  [ -z \"$picture\" ] || install -Dm644 \"$picture\" \"$pkgdir/usr/share/pixmaps/{slug}.png\"
  install -d \"$pkgdir/usr/share/applications\"
  sed -E 's|^Exec=.*|Exec={slug} %U|; s|^Icon=.*|Icon={slug}|; /^TryExec=/d' \"$entry\" > \"$pkgdir/usr/share/applications/{slug}.desktop\"
}}
", me = p.login, sum = shell(sum), lic = shell(lic)).into());
    }
    if let Some(f) = p.pattern("windows") {
        let msi = f.to_lowercase().ends_with(".msi");
        let id = p.called("winget");
        let head = format!("PackageIdentifier: {id}\nPackageVersion: \"{{{{version}}}}\"\n");
        let tail = |t: &str| format!("ManifestType: {t}\nManifestVersion: 1.10.0\n");
        o.insert(format!("winget/{id}.installer.yaml"), format!("{head}InstallerType: {}\nInstallers:\n  - Architecture: x64\n    InstallerUrl: {{{{windows_url}}}}\n    InstallerSha256: {{{{windows_SHA256}}}}\n{}", if msi { "wix" } else { "nullsoft" }, tail("installer")).into());
        o.insert(format!("winget/{id}.locale.en-US.yaml"), format!("{head}PackageLocale: en-US\nPublisher: {}\nPublisherUrl: https://github.com/{owner}\nPackageName: {}\nPackageUrl: {url}\nLicense: {}\nShortDescription: {}\nReleaseNotesUrl: {url}/releases\n{}", quoted(owner), quoted(&p.name), quoted(lic), quoted(sum), tail("defaultLocale")).into());
        o.insert(
            format!("winget/{id}.yaml"),
            format!("{head}DefaultLocale: en-US\n{}", tail("version")).into(),
        );
        let c = p.called("choco");
        // Chocolatey wants at least 30 characters here.
        let long = format!("{sum}. {} is made by {owner}. Its project page is {url}.", p.name);
        o.insert(
            "choco/package.nuspec".into(),
            format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>
<package xmlns=\"http://schemas.microsoft.com/packaging/2015/06/nuspec.xsd\">
  <metadata>
    <id>{c}</id>
    <version>{{{{version}}}}</version>
    <title>{t}</title>
    <authors>{owner}</authors>
    <owners>{me}</owners>
    <projectUrl>{url}</projectUrl>
    <projectSourceUrl>{url}</projectSourceUrl>
    <packageSourceUrl>https://github.com/{home}</packageSourceUrl>
    <licenseUrl>{url}/blob/HEAD/LICENSE</licenseUrl>
    <releaseNotes>{url}/releases</releaseNotes>
    <requireLicenseAcceptance>false</requireLicenseAcceptance>
    <tags>{c}</tags>
    <summary>{s}</summary>
    <description>{d}</description>
  </metadata>
  <files>
    <file src=\"tools\\**\" target=\"tools\" />
  </files>
</package>
",
                t = xml(&p.name),
                me = p.login,
                home = p.home(),
                s = xml(sum),
                d = xml(&long)
            )
            .into(),
        );
        o.insert(
            "choco/tools/chocolateyinstall.ps1".into(),
            format!(
                "$ErrorActionPreference = 'Stop'
$package = @{{
  packageName    = $env:ChocolateyPackageName
  fileType       = '{}'
  url64bit       = '{{{{windows_url}}}}'
  checksum64     = '{{{{windows_sha256}}}}'
  checksumType64 = 'sha256'
  silentArgs     = '{}'
  validExitCodes = @(0, 3010)
}}
Install-ChocolateyPackage @package
",
                if msi { "msi" } else { "exe" },
                if msi { "/qn /norestart" } else { "/S" }
            )
            .into(),
        );
    }
    for (k, v) in &p.edits {
        if let (Some(x), Some(t)) = (o.get_mut(k), v.as_str()) {
            *x = t.into();
        }
    }
    o
}

/// The stores that can be sent to right now: picked, and the release has a file for them.
fn ready(p: &Project) -> Vec<&str> {
    let fits = |s: &str| match s {
        "snap" | "aur" => p.pattern("linux").is_some(),
        "winget" | "choco" => p.pattern("windows").is_some(),
        "play" => p.own && p.pattern("bundle").is_some() && !p.app_id.is_empty(),
        "own" => p.pattern("android").is_some(),
        _ => false,
    };
    SENDS.iter().map(|x| x.0).filter(|s| p.on.iter().any(|o| o == s) && fits(s)).collect()
}

/// Everything that goes into the project on GitHub.
pub fn files(p: &Project) -> Vec<(String, String)> {
    let stores: Vec<&str> = ready(p).into_iter().filter(|s| *s != "own").collect();
    if stores.is_empty() {
        return vec![];
    }
    let when = match (stores.iter().any(|s| p.auto.iter().any(|a| a == s)), p.own) {
        (false, _) => String::new(),
        (true, true) => "  release: { types: [published] }".into(),
        // Nobody tells us when someone else makes a release, so look once a day.
        (true, false) => format!(
            "  schedule: [{{ cron: \"{} 5 * * *\" }}]",
            p.slug().bytes().map(u32::from).sum::<u32>() % 60
        ),
    };
    let mut flow = include_str!("publish/head.yml")
        .replace("#AUTO#\n", &if when.is_empty() { String::new() } else { when + "\n" });
    let mut conf = json!({ "source": p.repo, "auto": p.auto });
    for s in &stores {
        flow += match *s {
            "snap" => include_str!("publish/snap.yml"),
            "aur" => include_str!("publish/aur.yml"),
            "winget" => include_str!("publish/winget.yml"),
            "choco" => include_str!("publish/choco.yml"),
            _ => include_str!("publish/play.yml"),
        };
        let kind = match *s {
            "snap" | "aur" => "linux",
            "play" => "bundle",
            _ => "windows",
        };
        conf[*s] = json!({ "name": p.called(s), "files": { kind: p.pattern(kind) } });
        if *s == "aur" {
            conf["aur"]["command"] = json!(p.slug());
        }
    }
    let mut l = vec![
        (format!(".github/workflows/{FLOW}"), flow),
        (".fluidstore/publish.json".into(), serde_json::to_string_pretty(&conf).unwrap_or_default() + "\n"),
        (".fluidstore/release.sh".into(), include_str!("publish/release.sh").into()),
    ];
    let has = |x: &str| stores.contains(&x);
    if has("snap") {
        l.push((".fluidstore/open.sh".into(), include_str!("publish/open.sh").into()));
    }
    if has("aur") {
        l.push((".fluidstore/arch.sh".into(), include_str!("publish/arch.sh").into()));
    }
    if has("winget") || has("choco") {
        l.push((".fluidstore/windows.ps1".into(), include_str!("publish/windows.ps1").into()));
    }
    for (path, t) in packaging(p) {
        if has(path.split('/').next().unwrap_or("")) {
            l.push((format!(".fluidstore/{path}"), t.as_str().unwrap_or("").into()));
        }
    }
    l
}

// ---- writing to GitHub ----

/// Puts files into a project as one commit. Says whether anything changed.
fn commit(r: &dyn Runner, repo: &str, files: &[(String, String)], message: &str) -> Result<bool, Error> {
    let what = format!("add files to {repo}");
    let branch = text(&get(r, &format!("/repos/{repo}"), &what)?, "default_branch").to_string();
    let head = get(r, &format!("/repos/{repo}/git/ref/heads/{branch}"), &what)?["object"]["sha"].clone();
    let base = get(r, &format!("/repos/{repo}/git/commits/{}", head.as_str().unwrap_or("")), &what)?["tree"]
        ["sha"]
        .clone();
    let l: Vec<Value> = files
        .iter()
        .map(|(p, t)| json!({ "path": p, "mode": "100644", "type": "blob", "content": t }))
        .collect();
    let tree = good(
        r.api("POST", &format!("/repos/{repo}/git/trees"), Some(&json!({ "base_tree": base, "tree": l })))?,
        &what,
    )?["sha"]
        .clone();
    if tree == base {
        return Ok(false);
    }
    let new = good(
        r.api(
            "POST",
            &format!("/repos/{repo}/git/commits"),
            Some(&json!({ "message": message, "tree": tree, "parents": [head] })),
        )?,
        &what,
    )?["sha"]
        .clone();
    // Without force: if someone else changed the project in the meantime, nothing of theirs is lost.
    let done = r.api(
        "PATCH",
        &format!("/repos/{repo}/git/refs/heads/{branch}"),
        Some(&json!({ "sha": new, "force": false })),
    )?;
    if matches!(done.status, 403 | 409 | 422) {
        return fail(format!("The branch \"{branch}\" of {repo} is protected, or it just changed. Allow yourself to push to it on GitHub, or try again."));
    }
    good(done, &what)?;
    Ok(true)
}

/// Makes the project that does the sending, when it isn't the app's own.
fn ensure(r: &dyn Runner, p: &Project, store: &str) -> Result<String, Error> {
    let home = p.home_of(store);
    if home == p.repo {
        return Ok(home);
    }
    let mark = if store == "own" { "store.json" } else { "publish.json" };
    let there = r.api("GET", &format!("/repos/{home}"), None)?;
    if there.status == 200 {
        let desc = text(&there.body, "description");
        let ours = desc.ends_with("(made by FluidStore)")
            || r.api("GET", &format!("/repos/{home}/contents/.fluidstore/{mark}"), None)?.status == 200;
        return if ours {
            Ok(home)
        } else {
            fail(format!("You already have a project called {home} that FluidStore didn't make, so it was left alone. Rename it on GitHub, then try again."))
        };
    }
    if there.status != 404 {
        good(there, "look at your projects")?;
    }
    let (_, name) = home.split_once('/').unwrap_or(("", &home));
    let about = if store == "own" { "My Android store".into() } else { format!("Packages of {}", p.name) };
    good(r.api("POST", "/user/repos", Some(&json!({ "name": name, "description": format!("{about} (made by FluidStore)"), "auto_init": true, "has_wiki": false, "has_projects": false })))?, "make a new project for you")?;
    if store == "own" {
        let pages =
            r.api("POST", &format!("/repos/{home}/pages"), Some(&json!({ "build_type": "workflow" })))?;
        if pages.status != 409 {
            good(pages, "turn on the store's web page")?;
        }
    }
    Ok(home)
}

/// Locks a value so that only GitHub can open it, the way GitHub asks for.
fn seal(public: &str, value: &str) -> Result<String, Error> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let bad = || Error::Unreadable("GitHub's key".into());
    let k: [u8; 32] = STANDARD.decode(public).map_err(|_| bad())?.try_into().map_err(|_| bad())?;
    let k = crypto_box::PublicKey::from(k);
    Ok(STANDARD.encode(k.seal(&mut crypto_box::aead::OsRng, value.as_bytes()).map_err(|_| bad())?))
}

fn secret(r: &dyn Runner, repo: &str, name: &str, value: &str) -> Result<(), Error> {
    let k = get(r, &format!("/repos/{repo}/actions/secrets/public-key"), "keep your key safe")?;
    let body = json!({ "encrypted_value": seal(text(&k, "key"), value)?, "key_id": k["key_id"] });
    good(r.api("PUT", &format!("/repos/{repo}/actions/secrets/{name}"), Some(&body))?, "keep your key safe")
        .map(|_| ())
}

fn secret_of(store: &str) -> Result<&'static str, Error> {
    SENDS.iter().find(|x| x.0 == store).map(|x| x.1).ok_or(Error::Unsupported)
}

/// Looks at a key as far as that is possible from here, then hands it to GitHub. It isn't kept on this device.
fn key(r: &dyn Runner, p: &Project, store: &str, value: &str) -> Result<Value, Error> {
    let v = value.trim();
    let name = secret_of(store)?;
    let ok = match store {
        "winget" => {
            (v.starts_with("ghp_") || v.starts_with("gho_"))
                && v.len() > 30
                && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        "choco" => v.len() == 36 && v.chars().all(|c| c.is_ascii_hexdigit() || c == '-'),
        "play" => serde_json::from_str::<Value>(v)
            .is_ok_and(|j| j["type"] == "service_account" && !text(&j, "private_key").is_empty()),
        "snap" => {
            v.len() > 200
                && v.lines().all(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || "+/=-_".contains(c)))
        }
        _ => return Err(Error::Unsupported),
    };
    if !ok {
        return fail(match store {
            "winget" => "That doesn't look like the key. It starts with ghp_ and is one long word.",
            "choco" => "That doesn't look like the key. It looks like 8 letters and numbers, a dash, and so on.",
            "play" => "That isn't Google's key file. It ends in .json and Google makes it for a service account.",
            _ => "That doesn't look like the key. Copy everything the command printed, from the first letter to the last.",
        });
    }
    let home = ensure(r, p, store)?;
    secret(r, &home, name, v)?;
    Ok(json!({ "home": home }))
}

/// Makes a key pair for the AUR. The private half goes straight to GitHub, the public half to the person.
fn aur_key(r: &dyn Runner, p: &Project) -> Result<Value, Error> {
    let bad = |e: ssh_key::Error| Error::Failed(format!("The key couldn't be made: {e}"));
    let mut k = ssh_key::PrivateKey::random(&mut ssh_key::rand_core::OsRng, ssh_key::Algorithm::Ed25519)
        .map_err(bad)?;
    k.set_comment("fluidstore");
    let private = k.to_openssh(ssh_key::LineEnding::LF).map_err(bad)?;
    let public = k.public_key().to_openssh().map_err(bad)?;
    let home = ensure(r, p, "aur")?;
    secret(r, &home, "AUR_SSH_KEY", private.trim_end())?;
    Ok(json!({ "home": home, "public": public }))
}

/// Adds this app to the person's own Android store.
fn prepare_store(r: &dyn Runner, dir: Option<PathBuf>, p: &Project, only_try: bool) -> Result<(), Error> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let home = ensure(r, p, "own")?;
    let old = r.api("GET", &format!("/repos/{home}/contents/.fluidstore/store.json"), None)?;
    let old: Value = match old.status {
        404 => Value::Null,
        _ => {
            let t = text(&good(old, "read your store")?, "content").replace('\n', "");
            STANDARD
                .decode(t)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .ok_or_else(|| Error::Unreadable("your store's list of apps".into()))?
        }
    };
    let mut store = if old.is_null() {
        json!({ "name": format!("{}'s apps", p.login), "about": "Android apps, straight from the people who make them.", "apps": [] })
    } else {
        old
    };
    let mut me = json!({ "source": p.repo, "file": p.pattern("android"), "name": p.name, "summary": p.summary, "license": if p.license.is_empty() { "Unknown" } else { p.license.as_str() } });
    if let Some(l) = store["apps"].as_array_mut() {
        let out = l.iter().any(|a| a["source"] == me["source"] && a["waiting"] != true);
        if only_try && !out {
            me["waiting"] = json!(true);
        }
        l.retain(|a| a["source"] != me["source"]);
        l.push(me);
    }
    // The password that locks the store's key. Without it nobody could ever update these apps again, so a
    // copy stays on this device.
    if !names(r, &home)?.iter().any(|n| n == "STORE_PASS") {
        let pass = ssh_key::rand_core::RngCore::next_u64;
        let mut rng = ssh_key::rand_core::OsRng;
        let v: String = (0..4).map(|_| format!("{:016x}", pass(&mut rng))).collect();
        if let Some(d) = dir {
            keep(&d.join("android-store-password"), &v)?;
        }
        secret(r, &home, "STORE_PASS", &v)?;
    }
    commit(
        r,
        &home,
        &[
            (format!(".github/workflows/{STORE_FLOW}"), include_str!("publish/own.yml").into()),
            (".fluidstore/store.sh".into(), include_str!("publish/store.sh").into()),
            (
                ".fluidstore/store.json".into(),
                serde_json::to_string_pretty(&store).unwrap_or_default() + "\n",
            ),
        ],
        &format!("Add {} to the store", p.name),
    )?;
    Ok(())
}

/// Writes a file only this person can read. An older one is never lost.
fn keep(f: &std::path::Path, v: &str) -> Result<(), Error> {
    if f.exists() {
        let old = (1..).map(|n| f.with_extension(format!("old{n}"))).find(|p| !p.exists());
        let _ = old.map(|o| std::fs::rename(f, o));
    }
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(f)
        .and_then(|mut f| std::io::Write::write_all(&mut f, v.as_bytes()))
        .map_err(|e| Error::Failed(format!("The store's password couldn't be saved: {e}")))
}

/// Writes the files and starts the run: a try that sends nothing, or the real thing.
fn send(r: &dyn Runner, dir: Option<PathBuf>, p: &Project, only_try: bool) -> Result<Value, Error> {
    let l = ready(p);
    if l.is_empty() {
        return fail("None of the picked stores can take this release yet.");
    }
    let start = |home: &str, flow: &str, stores: &str| -> Result<(), Error> {
        let branch = text(&get(r, &format!("/repos/{home}"), "start the run")?, "default_branch").to_string();
        let tag = if flow == FLOW { newest_tag(r, p)? } else { String::new() };
        let body =
            json!({ "ref": branch, "inputs": { "tag": tag, "stores": stores, "try": only_try.to_string() } });
        // GitHub needs a moment before it knows a workflow that was just added.
        for wait in [0, 2, 4, 8] {
            std::thread::sleep(Duration::from_secs(wait));
            let a =
                r.api("POST", &format!("/repos/{home}/actions/workflows/{flow}/dispatches"), Some(&body))?;
            if !matches!(a.status, 404 | 422) {
                return good(a, "start the run").map(|_| ());
            }
        }
        fail(format!(
            "GitHub didn't start the run. Look at https://github.com/{home}/actions, then try again."
        ))
    };
    let mine: Vec<&str> = l.iter().copied().filter(|s| *s != "own").collect();
    if !mine.is_empty() {
        let home = ensure(r, p, mine[0])?;
        commit(r, &home, &files(p), "Publish to app stores with FluidStore")?;
        start(&home, FLOW, &mine.join(" "))?;
    }
    if l.contains(&"own") {
        prepare_store(r, dir, p, only_try)?;
        start(&p.store_home(), STORE_FLOW, "own")?;
    }
    Ok(json!({ "stores": l }))
}

fn newest_tag(r: &dyn Runner, p: &Project) -> Result<String, Error> {
    Ok(text(&get(r, &format!("/repos/{}/releases/latest", p.repo), "read the newest release")?, "tag_name")
        .into())
}

// ---- reading back ----

/// The names of the secrets a project has. Their values can't be read by anyone.
fn names(r: &dyn Runner, home: &str) -> Result<Vec<String>, Error> {
    let a = r.api("GET", &format!("/repos/{home}/actions/secrets?per_page=100"), None)?;
    if a.status == 404 || a.status == 403 {
        return Ok(vec![]);
    }
    Ok(good(a, "see which keys are there")?["secrets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| text(s, "name").to_string())
        .collect())
}

/// What the last runs did, newest first, and which keys are already there.
fn runs(r: &dyn Runner, p: &Project) -> Result<Value, Error> {
    let (mut l, mut keys) = (vec![], vec![]);
    let mut homes = vec![(p.home(), FLOW)];
    if p.on.iter().any(|s| s == "own") {
        homes.push((p.store_home(), STORE_FLOW));
    }
    for (home, flow) in homes {
        let have = names(r, &home)?;
        keys.extend(
            SENDS.iter().filter(|(s, n)| p.home_of(s) == home && have.iter().any(|h| h == n)).map(|x| x.0),
        );
        let a = r.api("GET", &format!("/repos/{home}/actions/workflows/{flow}/runs?per_page=6"), None)?;
        if a.status == 404 {
            continue;
        }
        for x in good(a, "see what happened")?["workflow_runs"].as_array().into_iter().flatten() {
            let id = x["id"].as_u64().unwrap_or(0);
            let jobs = get(r, &format!("/repos/{home}/actions/runs/{id}/jobs"), "see what happened")?;
            let jobs: Vec<Value> = jobs["jobs"].as_array().into_iter().flatten().filter(|j| j["conclusion"] != "skipped").map(|j| {
                let bad = j["conclusion"] == "failure";
                json!({ "store": j["name"], "id": j["id"], "done": j["status"] == "completed", "ok": j["conclusion"] == "success", "why": if bad { why(r, &home, j["id"].as_u64().unwrap_or(0)) } else { String::new() } })
            }).collect();
            let (try_, tag) = title(text(x, "display_title"));
            l.push(json!({ "home": home, "id": id, "try": try_, "version": tag, "at": x["created_at"], "url": x["html_url"], "done": x["status"] == "completed", "jobs": jobs }));
        }
    }
    l.sort_by(|a, b| text(b, "at").cmp(text(a, "at")));
    Ok(json!({ "keys": keys, "runs": l, "home": p.home() }))
}

/// "Try v1.2: snap aur" to (true, "1.2").
fn title(t: &str) -> (bool, String) {
    let (how, rest) = t.split_once(' ').unwrap_or((t, ""));
    let tag = rest.split(':').next().unwrap_or("").trim();
    (how == "Try", if tag.contains(' ') { String::new() } else { tag.trim_start_matches('v').into() })
}

/// The reason a job gave for stopping, in its own words.
fn why(r: &dyn Runner, home: &str, job: u64) -> String {
    let Ok(a) = r.api("GET", &format!("/repos/{home}/check-runs/{job}/annotations"), None) else {
        return String::new();
    };
    let l: Vec<String> = a
        .body
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["annotation_level"] == "failure")
        .map(|x| clean(text(x, "message"), 300))
        .filter(|m| !m.starts_with("Process completed"))
        .collect();
    l.first().cloned().unwrap_or_default()
}

/// The last lines of a job, for people who want to see them.
fn job_log(r: &dyn Runner, home: &str, job: u64) -> Result<Value, Error> {
    let home = github::repo(home).ok_or(Error::Unsupported)?;
    let a = r.api("GET", &format!("/repos/{home}/actions/jobs/{job}/logs"), None)?;
    let t = match good(a, "show the log")? {
        Value::String(s) => s,
        v => v.to_string(),
    };
    // Every line starts with the time, which only gets in the way.
    let l: Vec<&str> = t.lines().map(|l| l.split_once("Z ").map_or(l, |x| x.1)).collect();
    Ok(json!(plain(&l[l.len().saturating_sub(400)..].join("\n"))))
}

/// Without the codes that color a terminal.
fn plain(t: &str) -> String {
    let mut o = String::new();
    let mut c = t.chars();
    while let Some(x) = c.next() {
        if x == '\u{1b}' {
            c.by_ref().find(|y| y.is_ascii_alphabetic());
        } else if x == '\n' || !x.is_control() {
            o.push(x);
        }
    }
    o
}

/// What each store itself says about this app: {"snap": {"version", "state", "link"}}.
fn find(r: &dyn Runner, p: &Project) -> Value {
    let mut o = Map::new();
    let read = |u: &str| r.fetch(u, None).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    for s in &p.on {
        let n = p.called(s);
        let live =
            |v: &str, l: String| (!v.is_empty()).then(|| json!({ "version": v, "state": "live", "link": l }));
        let x = match s.as_str() {
            "snap" => {
                read(&format!("https://api.snapcraft.io/v2/snaps/info/{n}?fields=version")).and_then(|v| {
                    let c = v["channel-map"]
                        .as_array()?
                        .iter()
                        .find(|c| c["channel"]["name"] == "stable")?
                        .clone();
                    live(text(&c, "version"), format!("https://snapcraft.io/{n}"))
                })
            }
            "aur" => read(&format!("https://aur.archlinux.org/rpc/v5/info?arg[]={n}")).and_then(|v| {
                let t = text(&v["results"][0], "Version").to_string();
                live(
                    t.rsplit_once('-').map_or(t.as_str(), |x| x.0),
                    format!("https://aur.archlinux.org/packages/{n}"),
                )
            }),
            "choco" => choco(r, &n, &p.version),
            "winget" => winget(r, &n, &p.version),
            "own" => own_store(r, p),
            _ => None,
        };
        if let Some(x) = x {
            o.insert(s.clone(), x);
        }
    }
    json!(o)
}

/// What the person's own store hands out right now.
fn own_store(r: &dyn Runner, p: &Project) -> Option<Value> {
    let at = format!("https://{}.github.io/{STORE}", p.login.to_lowercase());
    let v: Value =
        serde_json::from_str(&r.fetch(&format!("{at}/fdroid/repo/index-v1.json"), None).ok()?).ok()?;
    let here = format!("https://github.com/{}", p.repo);
    let app = v["apps"].as_array()?.iter().find(|a| text(a, "sourceCode").eq_ignore_ascii_case(&here))?;
    let version = text(&v["packages"][text(app, "packageName")][0], "versionName").to_string();
    let add = r.fetch(&format!("{at}/address.txt"), None).unwrap_or_default().trim().to_string();
    (!version.is_empty()).then(|| json!({ "version": version, "state": "live", "link": at, "add": add }))
}

fn choco(r: &dyn Runner, n: &str, v: &str) -> Option<Value> {
    let t = r
        .fetch(&format!("https://community.chocolatey.org/api/v2/Packages(Id='{n}',Version='{v}')"), None)
        .ok()?;
    let field = |k: &str| {
        t.split_once(&format!("<d:{k}>")).and_then(|x| x.1.split('<').next()).unwrap_or("").to_string()
    };
    let state = match field("PackageStatus").as_str() {
        "Approved" | "Exempted" => "live",
        "Rejected" => "refused",
        "" => return None,
        _ => "review",
    };
    Some(
        json!({ "version": v, "state": state, "link": format!("https://community.chocolatey.org/packages/{n}/{v}") }),
    )
}

fn winget(r: &dyn Runner, n: &str, v: &str) -> Option<Value> {
    let first = n.chars().next()?.to_ascii_lowercase();
    let dir = format!("manifests/{first}/{}", n.replace('.', "/"));
    let here = r.api("GET", &format!("/repos/microsoft/winget-pkgs/contents/{dir}/{v}"), None).ok()?;
    if here.status == 200 {
        return Some(
            json!({ "version": v, "state": "live", "link": format!("https://github.com/microsoft/winget-pkgs/tree/master/{dir}/{v}") }),
        );
    }
    let q = r
        .api(
            "GET",
            &format!(
                "/search/issues?per_page=5&q=repo:microsoft/winget-pkgs+type:pr+in:title+%22{n}%22+%22{v}%22"
            ),
            None,
        )
        .ok()?;
    let pr = q.body["items"].as_array()?.first()?.clone();
    let words: Vec<String> =
        pr["labels"].as_array().into_iter().flatten().map(|l| text(l, "name").to_string()).collect();
    let state = if pr["state"] == "open" {
        if words.iter().any(|w| w == "Needs-Author-Feedback") {
            "refused"
        } else {
            "review"
        }
    } else if pr["pull_request"]["merged_at"].is_string() {
        "live"
    } else {
        "refused"
    };
    Some(json!({ "version": v, "state": state, "link": pr["html_url"], "labels": words }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Progress, Tell};
    use crate::source::Plan;
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    /// A small GitHub: projects, their files, secrets and started runs.
    #[derive(Default)]
    struct Hub {
        repos: Mutex<HashMap<String, Value>>,
        files: Mutex<HashMap<String, String>>,
        secrets: Mutex<HashMap<String, String>>,
        runs: Mutex<Vec<(String, Value)>>,
        log: Mutex<Vec<String>>,
        key: Option<crypto_box::SecretKey>,
        trees: Mutex<Vec<Value>>,
    }
    fn hub() -> Hub {
        let h = Hub {
            key: Some(crypto_box::SecretKey::generate(&mut crypto_box::aead::OsRng)),
            ..Default::default()
        };
        let r = |n: &str, push: bool| {
            (
                n.to_string(),
                json!({ "full_name": n, "name": n.split('/').nth(1), "description": "A light", "private": false, "default_branch": "main", "license": { "spdx_id": "MIT" }, "permissions": { "push": push } }),
            )
        };
        *h.repos.lock().unwrap() = [r("sam/lantern", true), r("quillfold/inkwell", false)].into();
        h
    }
    impl Hub {
        fn open(&self, k: &str) -> String {
            use base64::{engine::general_purpose::STANDARD, Engine as _};
            let v = self.secrets.lock().unwrap()[k].clone();
            String::from_utf8(self.key.as_ref().unwrap().unseal(&STANDARD.decode(v).unwrap()).unwrap())
                .unwrap()
        }
    }
    impl Runner for Hub {
        fn has(&self, _: &str) -> bool {
            false
        }
        fn read(&self, _: &Plan, _: Duration) -> Result<String, Error> {
            Err(Error::Offline)
        }
        fn change(&self, _: &Plan, _: Tell, _: &AtomicBool) -> Result<(), Error> {
            Err(Error::Offline)
        }
        fn start(&self, _: &Plan) -> Result<(), Error> {
            Err(Error::Offline)
        }
        fn download(
            &self,
            _: &str,
            _: &Path,
            _: &mut dyn FnMut(Progress),
            _: &AtomicBool,
        ) -> Result<String, Error> {
            Err(Error::Offline)
        }
        fn fetch(&self, url: &str, _: Option<&str>) -> Result<String, Error> {
            Ok(match url {
                u if u.contains("/lantern?fields") => r#"{"channel-map":[{"channel":{"name":"edge"},"version":"9"},{"channel":{"name":"stable"},"version":"1.6.1"}]}"#,
                u if u.contains("aur.archlinux.org") => r#"{"results":[{"Version":"1.6.2-1"}]}"#,
                u if u.contains("chocolatey") => "<d:PackageStatus>Submitted</d:PackageStatus>",
                _ => return Err(Error::Offline),
            }.into())
        }
        fn api(&self, m: &str, path: &str, b: Option<&Value>) -> Result<Reply, Error> {
            use base64::{engine::general_purpose::STANDARD, Engine as _};
            self.log.lock().unwrap().push(format!("{m} {path}"));
            let ok = |body: Value| Ok(Reply { status: 200, body, scopes: Some("repo, workflow".into()) });
            let no = || Ok(Reply { status: 404, body: json!({ "message": "Not Found" }), scopes: None });
            if path == "/user" {
                return ok(json!({ "login": "sam" }));
            }
            if path.starts_with("/user/repos") {
                if m == "POST" {
                    let n = format!("sam/{}", text(b.unwrap(), "name"));
                    let v = json!({ "full_name": n, "description": b.unwrap()["description"], "default_branch": "main", "permissions": { "push": true } });
                    self.repos.lock().unwrap().insert(n, v.clone());
                    return ok(v);
                }
                return ok(json!(self.repos.lock().unwrap().values().cloned().collect::<Vec<_>>()));
            }
            let mut w = path.trim_start_matches("/repos/").splitn(3, '/');
            let repo = format!(
                "{}/{}",
                w.next().unwrap_or(""),
                w.next().unwrap_or("").split('?').next().unwrap_or("")
            );
            let rest = w.next().unwrap_or("");
            let Some(r) = self.repos.lock().unwrap().get(&repo).cloned() else { return no() };
            match rest {
                "" => ok(r),
                "releases/latest" => ok(
                    json!({ "tag_name": "v1.6.2", "assets": (["Lantern-1.6.2-x86_64.AppImage", "Lantern-1.6.2-setup.exe", "Lantern-1.6.2.apk", "lantern_1.6.2_amd64.deb"].map(|n| json!({ "name": n, "browser_download_url": "https://x/", "size": 1 }))) }),
                ),
                "actions/secrets/public-key" => ok(
                    json!({ "key": STANDARD.encode(self.key.as_ref().unwrap().public_key().as_bytes()), "key_id": "1" }),
                ),
                "actions/secrets?per_page=100" => ok(
                    json!({ "secrets": self.secrets.lock().unwrap().keys().filter_map(|k| k.strip_prefix(&format!("{repo}:"))).map(|n| json!({ "name": n })).collect::<Vec<_>>() }),
                ),
                "git/ref/heads/main" => ok(json!({ "object": { "sha": "c0" } })),
                "git/commits/c0" => ok(json!({ "tree": { "sha": "t0" } })),
                "git/trees" => {
                    self.trees.lock().unwrap().push(b.unwrap()["tree"].clone());
                    ok(json!({ "sha": "t1" }))
                }
                "git/commits" => ok(json!({ "sha": "c1" })),
                "git/refs/heads/main" => {
                    assert_eq!(b.unwrap()["force"], false);
                    for f in self.trees.lock().unwrap().pop().unwrap().as_array().unwrap() {
                        self.files
                            .lock()
                            .unwrap()
                            .insert(format!("{repo}:{}", text(f, "path")), text(f, "content").into());
                    }
                    ok(json!({}))
                }
                "pages" => ok(json!({})),
                x if x.starts_with("actions/secrets/") => {
                    self.secrets
                        .lock()
                        .unwrap()
                        .insert(format!("{repo}:{}", &x[16..]), text(b.unwrap(), "encrypted_value").into());
                    ok(Value::Null)
                }
                x if x.ends_with("/dispatches") => {
                    self.runs.lock().unwrap().push((format!("{repo}:{x}"), b.unwrap().clone()));
                    ok(Value::Null)
                }
                x if x.starts_with("contents/") => {
                    match self.files.lock().unwrap().get(&format!("{repo}:{}", &x[9..])) {
                        Some(t) => ok(json!({ "content": STANDARD.encode(t) })),
                        None => no(),
                    }
                }
                x if x.ends_with("runs?per_page=6") => ok(
                    json!({ "workflow_runs": [{ "id": 7, "display_title": "Try v1.6.2: snap aur", "status": "completed", "created_at": "2026-12-28" }] }),
                ),
                "actions/runs/7/jobs" => ok(
                    json!({ "jobs": [{ "id": 1, "name": "snap", "status": "completed", "conclusion": "success" }, { "id": 2, "name": "aur", "status": "completed", "conclusion": "failure" }, { "id": 3, "name": "choco", "status": "completed", "conclusion": "skipped" }] }),
                ),
                "check-runs/2/annotations" => ok(
                    json!([{ "annotation_level": "failure", "message": "Process completed with exit code 1." }, { "annotation_level": "failure", "message": "It doesn't open" }]),
                ),
                _ => no(),
            }
        }
    }
    fn project(h: &Hub, repo: &str, on: &[&str]) -> Value {
        let l = look(h, repo).unwrap();
        let mut p = l.clone();
        p["on"] = json!(on);
        p["summary"] = json!("Sam's light: \"warm\" & <soft>");
        json!({ "project": p })
    }

    #[test]
    fn finds_projects_and_what_fits() {
        let h = hub();
        let l = projects(&h).unwrap();
        assert_eq!(l.as_array().unwrap().len(), 1, "only what the person can change");
        let l = look(&h, "https://github.com/sam/lantern").unwrap();
        assert_eq!(
            (l["own"].as_bool(), text(&l, "version"), l["may"].as_bool()),
            (Some(true), "1.6.2", Some(true))
        );
        assert_eq!(
            l["takes"],
            json!({ "linux": "Lantern-1.6.2-x86_64.AppImage", "windows": "Lantern-1.6.2-setup.exe", "android": "Lantern-1.6.2.apk", "bundle": null, "plasma": null })
        );
        assert!(look(&h, "sam/nothing").is_err());
    }

    #[test]
    fn makes_careful_packaging_files() {
        let h = hub();
        let f = packaging(&Project::read(&project(&h, "sam/lantern", &[])).unwrap());
        let t = |k: &str| f[k].as_str().unwrap();
        assert!(t("snap/snapcraft.yaml").contains(r#"summary: "Sam's light: \"warm\" & <soft>""#));
        assert!(t("snap/snapcraft.yaml").contains("version: \"{{version}}\""));
        assert!(t("aur/PKGBUILD").contains(r"pkgdesc='Sam'\''s light:"));
        assert!(t("aur/PKGBUILD").contains("source=('lantern-{{pkgver}}.AppImage::{{linux_url}}')"));
        assert!(t("choco/package.nuspec").contains("&quot;warm&quot; &amp; &lt;soft&gt;"));
        assert!(t("winget/sam.lantern.installer.yaml").contains("InstallerType: nullsoft"));
        // What someone wrote stays, and other names are ignored.
        let mut p = project(&h, "sam/lantern", &["aur"]);
        p["project"]["edits"] = json!({ "aur/PKGBUILD": "mine", "../../evil": "x" });
        let l = files(&Project::read(&p).unwrap());
        assert!(l.iter().any(|(k, v)| k == ".fluidstore/aur/PKGBUILD" && v == "mine"));
        assert!(!l.iter().any(|(k, _)| k.contains("..") || k.contains("snap")));
    }

    #[test]
    fn sends_only_what_is_ready_and_never_touches_other_projects() {
        let h = hub();
        let mut a = project(&h, "sam/lantern", &["snap", "winget", "play"]);
        a["do"] = json!("send");
        call(&h, None, &a).unwrap();
        let runs = h.runs.lock().unwrap().clone();
        assert_eq!(
            runs[0].1["inputs"],
            json!({ "tag": "v1.6.2", "stores": "snap winget", "try": "true" }),
            "a try unless told otherwise"
        );
        let flow = h.files.lock().unwrap()["sam/lantern:.github/workflows/fluidstore-publish.yml"].clone();
        assert!(flow.contains("  snap:\n") && !flow.contains("  aur:\n"));

        let h = hub();
        let mut a = project(&h, "quillfold/inkwell", &["snap", "own"]);
        a["do"] = json!("send");
        a["try"] = json!(false);
        a["project"]["auto"] = json!(["snap"]);
        call(&h, None, &a).unwrap();
        assert!(!h.log.lock().unwrap().iter().any(|l| !l.starts_with("GET") && l.contains("quillfold")));
        let f = h.files.lock().unwrap();
        assert!(f["sam/inkwell-packages:.fluidstore/snap/snapcraft.yaml"].starts_with("name: inkwell-sam\n"));
        assert!(
            f["sam/inkwell-packages:.github/workflows/fluidstore-publish.yml"].contains("schedule: [{ cron:")
        );
        let store: Value = serde_json::from_str(&f["sam/android-store:.fluidstore/store.json"]).unwrap();
        assert_eq!(
            (&store["apps"][0]["file"], &store["apps"][0]["waiting"]),
            (&json!("Lantern-*.apk"), &Value::Null)
        );
        drop(f);
        assert_eq!(h.open("sam/android-store:STORE_PASS").len(), 64);
        // A second app joins the same store, and the password stays the same.
        let was = h.open("sam/android-store:STORE_PASS");
        let mut a = project(&h, "sam/lantern", &["own"]);
        a["do"] = json!("send");
        call(&h, None, &a).unwrap();
        let store: Value =
            serde_json::from_str(&h.files.lock().unwrap()["sam/android-store:.fluidstore/store.json"])
                .unwrap();
        assert_eq!(
            (store["apps"].as_array().unwrap().len(), h.open("sam/android-store:STORE_PASS")),
            (2, was)
        );
    }

    #[test]
    fn leaves_a_project_alone_that_it_did_not_make() {
        let h = hub();
        h.repos.lock().unwrap().insert(
            "sam/android-store".into(),
            json!({ "full_name": "sam/android-store", "description": "My shop", "default_branch": "main" }),
        );
        let mut a = project(&h, "sam/lantern", &["own"]);
        a["do"] = json!("send");
        assert!(matches!(call(&h, None, &a), Err(Error::Failed(m)) if m.contains("left alone")));
        assert!(h.files.lock().unwrap().is_empty() && h.secrets.lock().unwrap().is_empty());
    }

    #[test]
    fn keys_are_checked_locked_and_only_github_can_read_them() {
        let h = hub();
        let p = |s: &str, v: &str| {
            let mut a = project(&h, "sam/lantern", &["winget"]);
            (a["do"], a["store"], a["value"]) = (json!("key"), json!(s), json!(v));
            call(&h, None, &a)
        };
        for (s, v) in [
            ("winget", "hello"),
            ("choco", "x"),
            ("play", "{}"),
            ("snap", "short"),
            ("own", "x"),
            ("what", "x"),
        ] {
            assert!(p(s, v).is_err(), "{s}");
        }
        let t = "ghp_0123456789abcdefghij0123456789abcdef";
        let out = p("winget", &format!(" {t}\n")).unwrap();
        assert!(!out.to_string().contains("ghp_"));
        assert_eq!(h.open("sam/lantern:WINGET_TOKEN"), t);
        let mut a = project(&h, "sam/lantern", &["aur"]);
        a["do"] = json!("aurkey");
        let v = call(&h, None, &a).unwrap();
        assert!(text(&v, "public").starts_with("ssh-ed25519 ") && !v.to_string().contains("PRIVATE"));
        let k = ssh_key::PrivateKey::from_openssh(h.open("sam/lantern:AUR_SSH_KEY")).unwrap();
        assert_eq!(k.public_key().to_openssh().unwrap(), text(&v, "public"));
    }

    #[test]
    fn reads_back_what_happened() {
        let h = hub();
        let mut a = project(&h, "sam/lantern", &["snap", "aur", "choco"]);
        a["do"] = json!("runs");
        let v = call(&h, None, &a).unwrap();
        let r = &v["runs"][0];
        assert_eq!(
            (r["try"].as_bool(), text(r, "version"), r["jobs"].as_array().unwrap().len()),
            (Some(true), "1.6.2", 2)
        );
        assert_eq!(r["jobs"][1]["why"], "It doesn't open");
        a["do"] = json!("where");
        let v = call(&h, None, &a).unwrap();
        assert_eq!(
            (&v["snap"]["version"], &v["aur"]["version"], &v["choco"]["state"]),
            (&json!("1.6.1"), &json!("1.6.2"), &json!("review"))
        );
        assert_eq!(title("Publish the newest releases: own"), (false, String::new()));
        assert_eq!(plain("\u{1b}[32mgood\u{1b}[0m\nx"), "good\nx");
    }
}
