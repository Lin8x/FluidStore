//! Apps that come straight from a project's releases: the Fluid apps and links people add.
use crate::assets::{self, Arch, Asset, Os};
use crate::desktop::{self, quote};
use crate::run::{Progress, Runner, Tell};
use crate::source::Error;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub files: Vec<Asset>,
}

/// "https://github.com/owner/name/…", "github.com/owner/name" or "owner/name" to "owner/name".
pub fn repo(text: &str) -> Option<String> {
    let t =
        text.trim().trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
    let host = t.split('/').next().unwrap_or("");
    let t = match t.strip_prefix("github.com/") {
        Some(r) => r,
        None if host.contains('.') => return None,
        None => t,
    };
    let mut p = t.split(['/', '?', '#']);
    let (o, n) = (p.next()?, p.next()?.trim_end_matches(".git"));
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !s.starts_with('.')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    (ok(o) && ok(n)).then(|| format!("{o}/{n}"))
}

/// The newest release. GitHub counts questions to its interface, 60 an hour without an account, but not
/// visits to its pages. So a page says which version is the newest, and the interface is only asked about
/// versions that are new here. When it wants a break, the page with the files does too.
pub fn latest(r: &dyn Runner, repo: &str) -> Result<Release, Error> {
    let to = r.leads_to(&format!("https://github.com/{repo}/releases/latest"));
    if let Some((home, tag)) = to.as_deref().and_then(tagged) {
        let api = format!("https://api.github.com/repos/{home}/releases/tags/{tag}");
        return r.fetch(&api, None).and_then(|t| read_release(&t)).or_else(|e| {
            let page = r.fetch(&format!("https://github.com/{home}/releases/expanded_assets/{tag}"), None);
            page.ok().and_then(|t| read_page(&t, &home, &tag)).ok_or(e)
        });
    }
    read_release(&r.fetch(&format!("https://api.github.com/repos/{repo}/releases/latest"), None)?)
}

/// "https://github.com/owner/name/releases/tag/v1" to "owner/name" and "v1".
fn tagged(url: &str) -> Option<(String, String)> {
    let (home, tag) = url.strip_prefix("https://github.com/")?.split_once("/releases/tag/")?;
    let ok = !tag.is_empty() && tag.chars().all(|c| c.is_ascii_alphanumeric() || "-._+~%".contains(c));
    (ok && repo(home)? == home).then(|| (home.to_string(), tag.to_string()))
}

/// The files of a release from GitHub's own page, each with the hash GitHub shows next to it.
fn read_page(page: &str, home: &str, tag: &str) -> Option<Release> {
    let at = format!("/{home}/releases/download/{tag}/");
    let link = format!("href=\"{at}");
    let l = page.split(&link).skip(1).filter_map(|t| {
        let name = t.split('"').next()?.to_string();
        let ok = !name.is_empty() && !name.contains(['/', '<', '&', '%']);
        let sha256 = t.split("sha256:").nth(1).and_then(|h| h.get(..64)).unwrap_or("").to_lowercase();
        // Without a hash there would be nothing to check the file against.
        let known = sha256.len() == 64 && sha256.chars().all(|c| c.is_ascii_hexdigit());
        (ok && known).then(|| Asset { url: format!("https://github.com{at}{name}"), name, size: 0, sha256 })
    });
    let files: Vec<Asset> = l.collect();
    let version = tag.trim_start_matches('v').to_string();
    (!files.is_empty()).then(|| Release { version, notes: String::new(), files })
}

/// One older release, by its version.
pub fn exactly(r: &dyn Runner, repo: &str, version: &str) -> Result<Release, Error> {
    let v = crate::source::check_version(version)?;
    let get = |t: &str| r.fetch(&format!("https://api.github.com/repos/{repo}/releases/tags/{t}"), None);
    let t = get(&format!("v{v}")).or_else(|_| get(v)).map_err(|e| match e {
        Error::Failed(m) if m.contains("404") => {
            Error::Failed(format!("The project doesn't offer version {v} any more."))
        }
        e => e,
    })?;
    read_release(&t)
}

pub fn read_release(out: &str) -> Result<Release, Error> {
    let v: Value = serde_json::from_str(out).map_err(|e| Error::Unreadable(e.to_string()))?;
    let tag = v["tag_name"].as_str().ok_or_else(|| Error::Unreadable("the release has no version".into()))?;
    let files = v["assets"].as_array().into_iter().flatten().filter_map(|a| {
        let url = a["browser_download_url"].as_str()?;
        Some(Asset {
            name: a["name"].as_str()?.into(),
            url: url.into(),
            size: a["size"].as_u64().unwrap_or(0),
            sha256: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase(),
        })
    });
    Ok(Release {
        version: tag.trim_start_matches('v').into(),
        notes: v["body"].as_str().unwrap_or("").chars().take(6000).collect(),
        files: files.collect(),
    })
}

/// The hash the project itself published for a file. With a key, the list must be signed by it.
pub fn expected(r: &dyn Runner, rel: &Release, file: &Asset, key: Option<&str>) -> Result<String, Error> {
    let get = |n: &str| rel.files.iter().find(|f| f.name == n).map(|f| r.fetch(&f.url, None)).transpose();
    let sums = match get("SHA256SUMS")? {
        Some(s) => Some(s),
        None => get("SHA256SUMS.txt")?,
    };
    if let Some(key) = key {
        let (Some(sums), Some(asc)) = (&sums, get("SHA256SUMS.asc")?) else {
            return Err(Error::Failed("This release isn't signed, so it wasn't installed.".into()));
        };
        if !signed(key, sums, &asc) {
            return Err(Error::Failed(
                "The signature doesn't match the app's official key, so it wasn't installed.".into(),
            ));
        }
    }
    let listed = sums.as_deref().and_then(|s| {
        s.lines()
            .filter_map(|l| l.trim().split_once(char::is_whitespace))
            .find(|(_, n)| n.trim().trim_start_matches('*').trim_start_matches("./") == file.name)
            .map(|(h, _)| h.to_lowercase())
    });
    match listed {
        Some(h) => Ok(h),
        None if key.is_some() => {
            Err(Error::Failed(format!("{} isn't in the signed list, so it wasn't installed.", file.name)))
        }
        // Projects without a list still get GitHub's own hash of the upload.
        None => Ok(file.sha256.clone()),
    }
}

pub fn signed(key: &str, text: &str, asc: &str) -> bool {
    use pgp::composed::{Deserializable, SignedPublicKey, StandaloneSignature};
    let (Ok((key, _)), Ok((sig, _))) =
        (SignedPublicKey::from_string(key), StandaloneSignature::from_string(asc))
    else {
        return false;
    };
    sig.verify(&key, text.as_bytes()).is_ok()
        || key.public_subkeys.iter().any(|k| sig.verify(k, text.as_bytes()).is_ok())
}

/// Everything needed to put one app on this device.
pub struct Install<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub summary: &'a str,
    pub repo: &'a str,
    pub key: Option<&'a str>,
    /// The AppImage to replace, when the app is already here.
    pub replace: Option<PathBuf>,
    pub icon: Option<&'a str>,
    /// This version instead of the newest one.
    pub version: Option<&'a str>,
}

/// Where AppImages go: the folder the person already uses, or ~/Applications.
pub fn app_dir() -> Option<PathBuf> {
    let h = desktop::home()?;
    let l = ["AppImages", "Applications"].map(|d| h.join(d));
    let there =
        l.iter().find(|d| d.is_dir() && may_write(d).is_ok()).or_else(|| l.iter().find(|d| d.is_dir()));
    Some(there.unwrap_or(&l[1]).clone())
}

/// Makes sure a folder is there and takes new files. Says which one and what helps when it doesn't.
fn may_write(dir: &Path) -> Result<(), Error> {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let probe = dir.join(format!(".fluidstore-{}-{n}", std::process::id()));
    let r = std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&probe, ""))
        .and_then(|_| std::fs::remove_file(&probe));
    r.map_err(|e| {
        let d = dir.display();
        Error::Failed(if e.kind() == std::io::ErrorKind::PermissionDenied && cfg!(unix) {
            format!("FluidStore may not save files in {d}. The folder probably belongs to the administrator. To get it back, run this in a terminal and try again: sudo chown -R \"$USER\" {}", quote(&d.to_string()))
        } else {
            format!("FluidStore can't save files in {d}: {e}")
        })
    })
}

pub fn install(r: &dyn Runner, a: &Install, tell: Tell, stop: &AtomicBool) -> Result<String, Error> {
    tell(Progress { percent: Some(0), step: "Looking for the newest version".into(), ..Default::default() });
    let rel = match a.version {
        Some(v) => exactly(r, a.repo, v)?,
        None => latest(r, a.repo)?,
    };
    let file = assets::pick(&rel.files, Os::here(), Arch::here(), None)
        .ok_or_else(|| Error::Failed("This release has no file for this device.".into()))?;
    let want = expected(r, &rel, file, a.key)?;
    let io = |e: std::io::Error| Error::Failed(e.to_string());
    let (dir, name) = if cfg!(windows) {
        (std::env::temp_dir().join("FluidStore"), file.name.clone())
    } else {
        if !file.name.to_lowercase().ends_with(".appimage") {
            return Err(Error::Failed("This project has no AppImage, the only kind FluidStore can install from a link on Linux so far.".into()));
        }
        match &a.replace {
            Some(p) => (
                p.parent().map(Path::to_path_buf).unwrap_or_default(),
                p.file_name().unwrap_or_default().to_string_lossy().into(),
            ),
            None => (app_dir().ok_or(Error::Unsupported)?, format!("{}.appimage", a.id)),
        }
    };
    // Before the download, so nobody waits for one that can't be kept.
    may_write(&dir)?;
    if cfg!(unix) && a.replace.is_none() {
        may_write(entry_path(a.id).ok_or(Error::Unsupported)?.parent().unwrap_or(&dir))?;
    }
    let (to, part) = (dir.join(&name), dir.join(format!(".{name}.part")));
    let got = r.download(&file.url, &part, tell, stop).inspect_err(|_| drop(std::fs::remove_file(&part)))?;
    if !want.is_empty() && got != want {
        let _ = std::fs::remove_file(&part);
        return Err(Error::Failed(
            "The download doesn't match what the project published, so it was thrown away.".into(),
        ));
    }
    tell(Progress { percent: Some(100), step: "Installing".into(), ..Default::default() });
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).map_err(io)?;
    }
    // Swapping the file in one step means a copy that is open right now keeps working.
    std::fs::rename(&part, &to).map_err(io)?;
    if cfg!(windows) {
        let mut c = if name.to_lowercase().ends_with(".msi") {
            let mut c = std::process::Command::new("msiexec");
            c.arg("/i").arg(&to);
            c
        } else if name.to_lowercase().ends_with(".exe") {
            std::process::Command::new(&to)
        } else {
            return Err(Error::Failed("This project has no installer for Windows.".into()));
        };
        let ok = c.status().map_err(io)?.success();
        let _ = std::fs::remove_file(&to);
        return if ok {
            Ok(rel.version)
        } else {
            Err(Error::Failed("The installer was closed or stopped before it finished.".into()))
        };
    }
    if a.replace.is_none() {
        write_entry(a, &to, &rel.version).map_err(io)?;
    } else {
        note_version(&to, &rel.version);
    }
    Ok(rel.version)
}

/// Gets the file that fits this phone, checked against what the project published.
pub fn fetch_apk(
    r: &dyn Runner,
    a: &Install,
    dir: &Path,
    tell: Tell,
    stop: &AtomicBool,
) -> Result<(PathBuf, String), Error> {
    let rel = match a.version {
        Some(v) => exactly(r, a.repo, v)?,
        None => latest(r, a.repo)?,
    };
    let file = assets::pick(&rel.files, Os::Android, Arch::here(), None)
        .ok_or_else(|| Error::Failed("This release has no file for this phone.".into()))?;
    let want = expected(r, &rel, file, a.key)?;
    std::fs::create_dir_all(dir).map_err(|e| Error::Failed(e.to_string()))?;
    let to = dir.join(format!("{}.apk", a.id));
    let got = r.download(&file.url, &to, tell, stop).inspect_err(|_| drop(std::fs::remove_file(&to)))?;
    if !want.is_empty() && got != want {
        let _ = std::fs::remove_file(&to);
        return Err(Error::Failed(
            "The download doesn't match what the project published, so it was thrown away.".into(),
        ));
    }
    Ok((to, rel.version))
}

fn entry_path(id: &str) -> Option<PathBuf> {
    Some(desktop::data_home()?.join("applications").join(format!("fluidstore-{id}.desktop")))
}

/// Writes a small file in one step. That also replaces one that belongs to someone else.
fn save(to: &Path, t: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(to.parent().unwrap_or(to))?;
    let part = to.with_extension("part");
    std::fs::write(&part, t)?;
    std::fs::rename(&part, to).inspect_err(|_| drop(std::fs::remove_file(&part)))
}

fn write_entry(a: &Install, file: &Path, version: &str) -> std::io::Result<()> {
    let one = |s: &str| s.replace(['\n', '\r'], " ");
    let icon = match (a.icon, desktop::data_home()) {
        (Some(svg), Some(d)) => {
            let name = format!("fluidstore-{}", a.id);
            let icons = d.join("icons/hicolor/scalable/apps");
            let near = file.parent().unwrap_or(file).join(".icons");
            // The usual folder is sometimes closed. An icon is never worth failing for, so it goes next to the app.
            if save(&icons.join(format!("{name}.svg")), svg).is_ok() {
                name
            } else if save(&near.join(format!("{name}.svg")), svg).is_ok() {
                near.join(format!("{name}.svg")).to_string_lossy().into()
            } else {
                "application-x-executable".into()
            }
        }
        _ => "application-x-executable".into(),
    };
    let p = entry_path(a.id).ok_or(std::io::ErrorKind::NotFound)?;
    save(
        &p,
        &format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={} %U\nIcon={icon}\nTerminal=false\nCategories=Utility;\nX-AppImage-Version={version}\nX-FluidStore-Repo={}\n",
            one(a.name),
            one(a.summary),
            quote(&file.to_string_lossy()),
            a.repo
        ),
    )
}

/// Keeps the version right in entries FluidStore wrote. Other people's entries are left alone.
fn note_version(file: &Path, version: &str) {
    let Some(dir) = desktop::data_home().map(|d| d.join("applications")) else { return };
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()) {
        let Ok(t) = std::fs::read_to_string(&f) else { continue };
        if desktop::read(&t)
            .is_some_and(|e| !e.repo.is_empty() && e.exec.iter().any(|w| Path::new(w) == file))
        {
            let t: Vec<String> = t
                .lines()
                .map(|l| {
                    if l.starts_with("X-AppImage-Version=") {
                        format!("X-AppImage-Version={version}")
                    } else {
                        l.into()
                    }
                })
                .collect();
            let _ = std::fs::write(&f, t.join("\n") + "\n");
        }
    }
}

/// Takes away an AppImage and its launcher entry. They go to the trash when there is one.
pub fn remove(r: &dyn Runner, e: &desktop::Entry) -> Result<(), Error> {
    let file = appimage(e).ok_or_else(|| {
        Error::Failed("This copy wasn't installed as an AppImage, so remove it where you got it.".into())
    })?;
    for p in [&file, &e.path] {
        let trashed = r.has("gio")
            && r.change(
                &crate::source::Plan::new("gio", &["trash", "--", &p.to_string_lossy()]),
                &mut |_| {},
                &AtomicBool::new(false),
            )
            .is_ok();
        if !trashed && p.exists() {
            std::fs::remove_file(p).map_err(|x| Error::Failed(x.to_string()))?;
        }
    }
    Ok(())
}

/// The AppImage a launcher entry opens, if it opens one.
pub fn appimage(e: &desktop::Entry) -> Option<PathBuf> {
    e.exec
        .iter()
        .find(|w| w.to_lowercase().ends_with(".appimage"))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_version_comes_from_a_page_that_is_not_counted() {
        let t = |u: &str| tagged(u).map(|(h, t)| format!("{h} {t}"));
        assert_eq!(t("https://github.com/a/b/releases/tag/v1.2").as_deref(), Some("a/b v1.2"));
        assert_eq!(t("https://github.com/a/b/releases"), None);
        assert_eq!(t("https://evil.org/a/b/releases/tag/v1"), None);
        assert_eq!(t("https://github.com/a/b/releases/tag/v1/../../x"), None);
        let h = "ab".repeat(32);
        let page = format!(
            "<a href=\"/a/b/releases/download/v1.2/x.AppImage\">x</a><span>sha256:{h}</span><a href=\"/a/b/releases/download/v1.2/old.zip\">no hash</a><a href=\"/a/b/archive/v1.2.zip\">"
        );
        let r = read_page(&page, "a/b", "v1.2").unwrap();
        assert_eq!((r.version.as_str(), r.files.len()), ("1.2", 1), "a file without a hash is left out");
        assert_eq!(r.files[0].url, "https://github.com/a/b/releases/download/v1.2/x.AppImage");
        assert_eq!(r.files[0].sha256, h);
        assert!(read_page("<html>", "a/b", "v1").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn says_which_folder_is_closed() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("fluidstore-closed-{}", std::process::id()));
        may_write(&d).unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        save(&d.join("a.svg"), "one").and_then(|_| save(&d.join("a.svg"), "two")).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("a.svg")).unwrap(), "two");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        if !crate::run::is_root() {
            let e = may_write(&d).unwrap_err().to_string();
            assert!(e.contains(&d.display().to_string()) && e.contains("sudo chown -R"), "{e}");
        }
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn reads_links() {
        for l in [
            "https://github.com/someone/lantern",
            "github.com/someone/lantern/releases/tag/v1",
            "someone/lantern",
            " https://www.github.com/someone/lantern.git ",
        ] {
            assert_eq!(repo(l).as_deref(), Some("someone/lantern"), "{l}");
        }
        for l in
            ["https://example.org/a/b", "lantern", "a/../b", "https://github.com/someone", "some one/x", ""]
        {
            assert_eq!(repo(l), None, "{l}");
        }
    }

    #[test]
    fn every_fluid_key_is_a_real_public_key() {
        use pgp::composed::{Deserializable, SignedPublicKey};
        for a in crate::fluid::APPS {
            if let Some(k) = a.key {
                SignedPublicKey::from_string(k).unwrap_or_else(|e| panic!("{}: {e}", a.name));
                assert!(!signed(k, "text", "not a signature"));
            }
        }
    }
}
