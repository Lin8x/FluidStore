//! What the app menu knows on Linux: which packages are apps, their icons, and how to open them.
use crate::run::{clean, Runner};
use crate::source::{Error, Package, Plan};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// One launcher entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub comment: String,
    pub icon: String,
    pub exec: Vec<String>,
    pub game: bool,
    pub terminal: bool,
    pub hidden: bool,
    pub version: String,
    pub flatpak: String,
    pub snap: String,
    /// Set in entries FluidStore wrote: the GitHub project the app came from.
    pub repo: String,
    /// Set in entries FluidStore wrote for a web app: its address.
    pub web: String,
}

/// Reads a .desktop file. Only the main section counts, not its extra actions.
pub fn read(text: &str) -> Option<Entry> {
    let main = text
        .lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['));
    let mut e = Entry::default();
    let (mut kind, mut exec) = ("Application", "");
    for l in main {
        let Some((k, v)) = l.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else { continue };
        match k {
            "Name" => e.name = v.into(),
            "Comment" => e.comment = v.into(),
            "Icon" => e.icon = v.into(),
            "Exec" => exec = v,
            "Type" => kind = v,
            "Categories" => e.game = v.split(';').any(|c| c == "Game"),
            "Terminal" => e.terminal = v == "true",
            "NoDisplay" | "Hidden" => e.hidden |= v == "true",
            "X-AppImage-Version" => e.version = v.trim_start_matches('v').into(),
            "X-Flatpak" => e.flatpak = v.into(),
            "X-SnapInstanceName" => e.snap = v.into(),
            "X-FluidStore-Repo" => e.repo = v.into(),
            "X-FluidStore-Web" => e.web = v.into(),
            _ => {}
        }
    }
    e.exec = words(exec);
    (kind == "Application" && !e.name.is_empty() && !e.exec.is_empty()).then_some(e)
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
    // Flatpak wraps file arguments in markers that mean nothing without a file.
    out.retain(|w| w != "@@" && w != "@@u");
    out
}

/// Quotes one word for an Exec line.
pub fn quote(w: &str) -> String {
    let mut s = String::from("\"");
    for c in w.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            s.push('\\');
        }
        s.push(c);
    }
    s.replace('%', "%%") + "\""
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|h| h.is_absolute())
}

pub fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home().map(|h| h.join(".local/share")))
}

/// Data folders, the person's own first, so those win over the system's.
pub fn data_dirs() -> Vec<PathBuf> {
    let own = std::env::var("APPDIR").unwrap_or_else(|_| "\0".into());
    let sys = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut v: Vec<PathBuf> = data_home().into_iter().collect();
    v.extend(home().map(|h| h.join(".local/share/flatpak/exports/share")));
    v.extend(sys.split(':').filter(|d| !d.starts_with(&own)).map(PathBuf::from));
    v.extend(
        ["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop", "/usr/local/share", "/usr/share"]
            .map(PathBuf::from),
    );
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| p.is_absolute() && seen.insert(p.components().collect::<PathBuf>()));
    v
}

#[derive(Default)]
pub struct Menu {
    pub entries: Vec<Entry>,
    dirs: Vec<PathBuf>,
}

impl Menu {
    pub fn read(dirs: &[PathBuf]) -> Menu {
        let mut m = Menu { entries: vec![], dirs: dirs.to_vec() };
        let mut seen = std::collections::HashSet::new();
        for d in dirs {
            let Ok(files) = std::fs::read_dir(d.join("applications")) else { continue };
            let mut files: Vec<PathBuf> = files
                .flatten()
                .map(|f| f.path())
                .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
                .collect();
            files.sort();
            for f in files {
                // The same file name in an earlier folder replaces this one.
                if !seen.insert(f.file_name().unwrap_or_default().to_owned()) {
                    continue;
                }
                if let Some(e) = std::fs::read_to_string(&f).ok().and_then(|t| read(&t)) {
                    m.entries.push(Entry { path: f, ..e });
                }
            }
        }
        m
    }

    /// The file behind an icon name, the sharpest that isn't huge.
    pub fn icon(&self, name: &str) -> String {
        if name.is_empty() {
            return String::new();
        }
        if name.starts_with('/') {
            return if Path::new(name).is_file() {
                name.into()
            } else {
                // Some launchers leave off the ending.
                ["png", "svg"]
                    .iter()
                    .map(|e| format!("{name}.{e}"))
                    .find(|p| Path::new(p).is_file())
                    .unwrap_or_default()
            };
        }
        if name.contains('/') {
            return String::new();
        }
        let name = name.trim_end_matches(".png").trim_end_matches(".svg");
        for d in &self.dirs {
            for size in ["128x128", "256x256", "scalable", "512x512", "96x96", "64x64", "48x48"] {
                for e in ["png", "svg"] {
                    let p = d.join("icons/hicolor").join(size).join("apps").join(format!("{name}.{e}"));
                    if p.is_file() {
                        return p.to_string_lossy().into();
                    }
                }
            }
        }
        // KDE and GNOME keep the icons of their own apps in their themes.
        for d in [
            "/usr/share/icons/breeze/apps/64",
            "/usr/share/icons/breeze/apps/48",
            "/usr/share/icons/Adwaita/scalable/apps",
            "/usr/share/pixmaps",
        ] {
            for e in ["svg", "png"] {
                let p = Path::new(d).join(format!("{name}.{e}"));
                if p.is_file() {
                    return p.to_string_lossy().into();
                }
            }
        }
        String::new()
    }

    /// Adds names, icons and types to installed packages.
    pub fn describe(&self, list: &mut [Package], runner: &dyn Runner) {
        let owners = self.owners(list, runner);
        let mut by: HashMap<(&str, String), &Entry> = HashMap::new();
        for e in &self.entries {
            if !e.flatpak.is_empty() {
                by.entry(("flatpak", e.flatpak.clone())).or_insert(e);
            } else if !e.snap.is_empty() {
                by.entry(("snap", e.snap.clone())).or_insert(e);
            } else if let Some((src, pkg)) = owners.get(&e.path) {
                // A package can hold several entries. Prefer one that shows in the menu.
                let old = by.entry((src, pkg.clone())).or_insert(e);
                if old.hidden && !e.hidden {
                    *old = e;
                }
            }
        }
        for p in list {
            let plain = p.id.split(':').next().unwrap_or(&p.id).to_string();
            if let Some(e) = by
                .get(&(p.source.as_str(), plain))
                .filter(|e| !e.hidden || matches!(p.source.as_str(), "flatpak" | "snap"))
            {
                p.what = if e.game { "game" } else { "app" }.into();
                p.name = e.name.clone();
                p.icon = self.icon(&e.icon);
                p.opens = true;
                if p.summary.is_empty() {
                    p.summary = e.comment.clone();
                }
            }
        }
    }

    /// Which package each launcher file belongs to.
    fn owners(&self, list: &[Package], runner: &dyn Runner) -> HashMap<PathBuf, (&'static str, String)> {
        let has = |s: &str| list.iter().any(|p| p.source == s);
        let files: Vec<&str> = self
            .entries
            .iter()
            .filter(|e| e.path.starts_with("/usr/share/applications"))
            .filter_map(|e| e.path.to_str())
            .collect();
        let mut out = HashMap::new();
        if files.is_empty() {
            return out;
        }
        let ask = |program: &str, first: &[&str]| {
            let args: Vec<&str> = first.iter().chain(files.iter()).copied().collect();
            runner.read(&Plan::new(program, &args).ok(&[1]), Duration::from_secs(20)).unwrap_or_default()
        };
        if has("apt") {
            // "name, other: /usr/share/applications/x.desktop"
            for l in ask("dpkg", &["-S"]).lines() {
                if let Some((n, f)) = l.split_once(": /") {
                    let n = n.split(',').next().unwrap_or(n).split(':').next().unwrap_or(n);
                    out.insert(PathBuf::from(format!("/{f}")), ("apt", n.trim().to_string()));
                }
            }
        } else if has("pacman") {
            // "/usr/share/applications/x.desktop is owned by name 1.0-1"
            for l in ask("pacman", &["-Qo"]).lines() {
                if let Some((f, r)) = l.split_once(" is owned by ") {
                    out.insert(
                        PathBuf::from(f),
                        ("pacman", r.split_whitespace().next().unwrap_or("").to_string()),
                    );
                }
            }
        } else if let Some(src) = ["dnf", "zypper"].into_iter().find(|s| has(s)) {
            // One line per file, in order.
            for (l, f) in ask("rpm", &["-qf", "--qf", "%{NAME}\\n"]).lines().zip(&files) {
                if !l.contains(' ') {
                    out.insert(PathBuf::from(f), (src, l.trim().to_string()));
                }
            }
        }
        out
    }

    /// The entry that opens a package.
    pub fn entry_of(&self, source: &str, id: &str, runner: &dyn Runner) -> Option<&Entry> {
        match source {
            "flatpak" => self.entries.iter().find(|e| e.flatpak == id),
            "snap" => self.entries.iter().find(|e| e.snap == id),
            _ => {
                let me = [Package { source: source.into(), id: id.into(), ..Default::default() }];
                let own = self.owners(&me, runner);
                let id = id.split(':').next().unwrap_or(id);
                let mut l: Vec<&Entry> =
                    self.entries.iter().filter(|e| own.get(&e.path).is_some_and(|o| o.1 == id)).collect();
                l.sort_by_key(|e| e.hidden);
                l.first().copied()
            }
        }
    }
}

/// Starts a program that keeps running on its own.
pub fn start(exec: &[String]) -> Result<(), Error> {
    use std::process::{Command, Stdio};
    let (p, args) = exec.split_first().ok_or(Error::Unsupported)?;
    let mut c = Command::new(p);
    clean(&mut c);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0); // Closing FluidStore must not close it.
    }
    if let Some(h) = home() {
        c.current_dir(h);
    }
    let mut child = c
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::Failed(e.to_string()))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_launcher_entries() {
        let t = "[Desktop Entry]\nName=FluidCamera\nName[de]=X\nCategories=Game;Photo;\nExec=env A=1 \"/home/sam/My Apps/fluidcamera.appimage\" %U @@u %u @@\nX-AppImage-Version=v0.7.0\n[Desktop Action photo]\nName=Take a photo\nExec=/wrong --photo\n";
        let e = read(t).unwrap();
        assert_eq!((e.name.as_str(), e.version.as_str(), e.game), ("FluidCamera", "0.7.0", true));
        assert_eq!(e.exec, ["env", "A=1", "/home/sam/My Apps/fluidcamera.appimage"]);
        assert!(read("[Desktop Entry]\nName=X\nExec=\n").is_none());
        assert!(read("[Desktop Entry]\nType=Link\nName=X\nExec=a\n").is_none());
        let odd = "/home/a \"b\" $c 100%/x";
        assert_eq!(words(&quote(odd)), [odd]);
    }

    #[test]
    fn finds_icons_and_lets_the_first_folder_win() {
        let t = std::env::temp_dir().join(format!("fs-menu-{}", std::process::id()));
        let (a, b) = (t.join("a"), t.join("b"));
        for d in [&a, &b] {
            std::fs::create_dir_all(d.join("applications")).unwrap();
        }
        std::fs::create_dir_all(b.join("icons/hicolor/48x48/apps")).unwrap();
        std::fs::create_dir_all(b.join("icons/hicolor/128x128/apps")).unwrap();
        std::fs::write(b.join("icons/hicolor/48x48/apps/pig.png"), "").unwrap();
        std::fs::write(b.join("icons/hicolor/128x128/apps/pig.png"), "").unwrap();
        std::fs::write(
            a.join("applications/p.desktop"),
            "[Desktop Entry]\nName=Mine\nExec=a\nX-Flatpak=org.example.P\nIcon=pig\n",
        )
        .unwrap();
        std::fs::write(b.join("applications/p.desktop"), "[Desktop Entry]\nName=Theirs\nExec=b\n").unwrap();
        let m = Menu::read(&[a, b]);
        assert_eq!(m.entries.len(), 1);
        assert_eq!(m.entries[0].name, "Mine");
        assert!(m.icon("pig").contains("128x128"));
        assert_eq!(m.icon("../../etc/passwd"), "");
        let mut l = [Package { source: "flatpak".into(), id: "org.example.P".into(), ..Default::default() }];
        m.describe(&mut l, &crate::run::System::default());
        assert_eq!((l[0].name.as_str(), l[0].what.as_str(), l[0].opens), ("Mine", "app", true));
        std::fs::remove_dir_all(t).unwrap();
    }
}
