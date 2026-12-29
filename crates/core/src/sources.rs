//! Every source that works through a command-line tool.
use crate::source::{
    check_id, check_version, clean_words, Action, Can, Error, Kind, Package, Plan, Query, Source,
};
use serde_json::Value;

type R<T> = Result<T, Error>;
type Parse = fn(&str, &Query, &str) -> R<Vec<Package>>;

/// `{id}`, `{q}` and `{origin}` are replaced. An empty list means "can't do that".
struct Tool {
    id: &'static str,
    name: &'static str,
    kind: Kind,
    program: &'static str,
    can: &'static [Can],
    installed: &'static [&'static str],
    updates: &'static [&'static str],
    search: &'static [&'static str],
    install: &'static [&'static str],
    /// The same with `{version}`. Empty when the source only has the newest.
    exact: &'static [&'static str],
    update: &'static [&'static str],
    update_all: &'static [&'static str],
    remove: &'static [&'static str],
    purge: &'static [&'static str],
    info: &'static [&'static str],
    held: &'static [&'static str],
    hold: &'static [&'static str],
    unhold: &'static [&'static str],
    /// Gets the newest package list, for tools that don't do it themselves.
    refresh: &'static [&'static str],
    /// Changes need the system's permission prompt.
    admin: bool,
    ok: &'static [i32],
    parse: Parse,
}

use Can::*;
const FULL: &[Can] = &[Search, List, Updates, Install, Update, Remove, Info];
const HOLDS: &[Can] = &[Search, List, Updates, Install, Update, Remove, Info, Hold];

const NONE: Tool = Tool {
    id: "",
    name: "",
    kind: Kind::Apps,
    program: "",
    can: &[],
    installed: &[],
    updates: &[],
    search: &[],
    install: &[],
    exact: &[],
    update: &[],
    update_all: &[],
    remove: &[],
    purge: &[],
    info: &[],
    held: &[],
    hold: &[],
    unhold: &[],
    refresh: &[],
    admin: false,
    ok: &[],
    parse: |_, _, _| Ok(vec![]),
};

#[rustfmt::skip]
static TOOLS: &[Tool] = &[
    // Flatpak asks for permission itself. snapd only does that in a terminal, so it gets the prompt here.
    Tool { id: "flatpak", name: "Flatpak", program: "flatpak", can: HOLDS,
        installed: &["flatpak", "list", "--app", "--columns=application,name,version,origin"],
        updates: &["flatpak", "remote-ls", "--updates", "--app", "--columns=application,name,version,origin,download-size"],
        search: &["flatpak", "search", "--columns=application,name,version,remotes,description", "{q}"],
        install: &["flatpak", "install", "-y", "--noninteractive", "{origin}", "{id}"],
        update: &["flatpak", "update", "-y", "--noninteractive", "{id}"],
        update_all: &["flatpak", "update", "-y", "--noninteractive"],
        remove: &["flatpak", "uninstall", "-y", "--noninteractive", "{id}"],
        purge: &["flatpak", "uninstall", "-y", "--noninteractive", "--delete-data", "{id}"], held: &["flatpak", "mask"], hold: &["flatpak", "mask", "{id}"], unhold: &["flatpak", "mask", "--remove", "{id}"], info: &["flatpak", "info", "{id}"], parse: flatpak, ..NONE },
    Tool { id: "snap", name: "Snap Store", program: "snap", can: HOLDS, admin: true,
        installed: &["snap", "list"], updates: &["snap", "refresh", "--list"], search: &["snap", "find", "{q}"],
        install: &["snap", "install", "{id}"], update: &["snap", "refresh", "{id}"], update_all: &["snap", "refresh"],
        remove: &["snap", "remove", "{id}"], purge: &["snap", "remove", "--purge", "{id}"], held: &["snap", "list"], hold: &["snap", "refresh", "--hold", "{id}"], unhold: &["snap", "refresh", "--unhold", "{id}"], info: &["snap", "info", "{id}"], parse: snap, ..NONE },
    Tool { id: "apt", name: "APT", kind: Kind::System, program: "apt-get", can: &[Search, List, Updates, Install, Update, Remove, Info, Hold, Refresh], admin: true,
        installed: &["dpkg-query", "-W", "-f=${db:Status-Abbrev}\\t${binary:Package}\\t${Version}\\t${binary:Summary}\\n"],
        updates: &["apt", "list", "--upgradable"], search: &["apt-cache", "search", "--", "{q}"],
        install: &["apt-get", "-o", "DPkg::Options::=--force-confdef", "-o", "DPkg::Options::=--force-confold", "-o", "APT::Status-Fd=1", "-o", "DPkg::Lock::Timeout=900", "install", "-y", "--", "{id}"], exact: &["apt-get", "-o", "DPkg::Options::=--force-confdef", "-o", "DPkg::Options::=--force-confold", "-o", "APT::Status-Fd=1", "-o", "DPkg::Lock::Timeout=900", "install", "-y", "--allow-downgrades", "--", "{id}={version}"], update: &["apt-get", "-o", "DPkg::Options::=--force-confdef", "-o", "DPkg::Options::=--force-confold", "-o", "APT::Status-Fd=1", "-o", "DPkg::Lock::Timeout=900", "install", "--only-upgrade", "-y", "--", "{id}"],
        update_all: &["apt-get", "-o", "DPkg::Options::=--force-confdef", "-o", "DPkg::Options::=--force-confold", "-o", "APT::Status-Fd=1", "-o", "DPkg::Lock::Timeout=900", "upgrade", "--with-new-pkgs", "-y"],
        remove: &["apt-get", "-o", "DPkg::Options::=--force-confdef", "-o", "DPkg::Options::=--force-confold", "-o", "APT::Status-Fd=1", "-o", "DPkg::Lock::Timeout=900", "remove", "-y", "--", "{id}"], purge: &["apt-get", "-o", "DPkg::Options::=--force-confdef", "-o", "DPkg::Options::=--force-confold", "-o", "APT::Status-Fd=1", "-o", "DPkg::Lock::Timeout=900", "purge", "-y", "--", "{id}"], held: &["apt-mark", "showhold"], hold: &["apt-mark", "hold", "--", "{id}"], unhold: &["apt-mark", "unhold", "--", "{id}"], info: &["apt-cache", "show", "--no-all-versions", "--", "{id}"], refresh: &["apt-get", "update"], parse: apt, ..NONE },
    Tool { id: "dnf", name: "DNF", kind: Kind::System, program: "dnf", can: FULL, admin: true, ok: &[100],
        installed: &["rpm", "-qa", "--qf", "%{NAME}\\t%{VERSION}-%{RELEASE}\\t%{SUMMARY}\\n"],
        updates: &["dnf", "-q", "check-update"], search: &["dnf", "-q", "search", "{q}"],
        install: &["dnf", "install", "-y", "--", "{id}"], exact: &["dnf", "install", "-y", "--", "{id}-{version}"], update: &["dnf", "upgrade", "-y", "--", "{id}"],
        update_all: &["dnf", "upgrade", "-y"], remove: &["dnf", "remove", "-y", "--", "{id}"], info: &["dnf", "-q", "info", "--", "{id}"], parse: dnf, ..NONE },
    Tool { id: "zypper", name: "Zypper", kind: Kind::System, program: "zypper", can: &[Search, List, Updates, Install, Update, Remove, Info, Refresh], admin: true, ok: &[100, 101, 104],
        installed: &["rpm", "-qa", "--qf", "%{NAME}\\t%{VERSION}-%{RELEASE}\\t%{SUMMARY}\\n"],
        updates: &["zypper", "-q", "--non-interactive", "list-updates"], search: &["zypper", "-q", "--non-interactive", "search", "{q}"],
        install: &["zypper", "--non-interactive", "install", "--", "{id}"], exact: &["zypper", "--non-interactive", "install", "--oldpackage", "--", "{id}={version}"], update: &["zypper", "--non-interactive", "update", "--", "{id}"],
        update_all: &["zypper", "--non-interactive", "update"], remove: &["zypper", "--non-interactive", "remove", "--", "{id}"], info: &["zypper", "-q", "--non-interactive", "info", "--", "{id}"], refresh: &["zypper", "--non-interactive", "refresh"], parse: zypper, ..NONE },
    // Arch doesn't support updating one package on its own, so every update is a full one.
    Tool { id: "pacman", name: "Pacman", kind: Kind::System, program: "pacman", can: FULL, admin: true, ok: &[1],
        installed: &["pacman", "-Q"], updates: &["pacman", "-Qu"], search: &["pacman", "-Ss", "--", "{q}"],
        install: &["pacman", "-S", "--noconfirm", "--needed", "--", "{id}"], update: &["pacman", "-Syu", "--noconfirm"],
        update_all: &["pacman", "-Syu", "--noconfirm"], remove: &["pacman", "-Rs", "--noconfirm", "--", "{id}"],
        purge: &["pacman", "-Rns", "--noconfirm", "--", "{id}"], info: &["pacman", "-Si", "--", "{id}"], parse: pacman, ..NONE },
    Tool { id: "apk", name: "Alpine APK", kind: Kind::System, program: "apk", can: &[Search, List, Updates, Install, Update, Remove, Info, Refresh], admin: true,
        installed: &["apk", "list", "--installed"], updates: &["apk", "list", "--upgradable"], search: &["apk", "search", "-v", "--", "{q}"],
        install: &["apk", "add", "--", "{id}"], update: &["apk", "add", "-u", "--", "{id}"], update_all: &["apk", "upgrade"],
        remove: &["apk", "del", "--", "{id}"], purge: &["apk", "del", "--purge", "--", "{id}"], info: &["apk", "info", "-d", "-w", "-s", "--", "{id}"], refresh: &["apk", "update"], parse: apk, ..NONE },
    Tool { id: "brew", name: "Homebrew", kind: Kind::System, program: "brew", can: &[Search, List, Updates, Install, Update, Remove, Info, Refresh], ok: &[1],
        installed: &["brew", "list", "--versions"], updates: &["brew", "outdated", "--json=v2"], search: &["brew", "search", "{q}"],
        install: &["brew", "install", "{id}"], update: &["brew", "upgrade", "{id}"], update_all: &["brew", "upgrade"],
        remove: &["brew", "uninstall", "{id}"], purge: &["brew", "uninstall", "--zap", "{id}"], info: &["brew", "desc", "{id}"], refresh: &["brew", "update"], parse: brew, ..NONE },
    Tool { id: "fwupd", name: "LVFS firmware", kind: Kind::Firmware, program: "fwupdmgr", can: &[List, Updates, Update], ok: &[2],
        installed: &["fwupdmgr", "get-devices", "--json"], updates: &["fwupdmgr", "get-updates", "--json"],
        update: &["fwupdmgr", "update", "{id}", "--assume-yes", "--no-reboot-check"],
        update_all: &["fwupdmgr", "update", "--assume-yes", "--no-reboot-check"], parse: fwupd, ..NONE },
    Tool { id: "winget", name: "WinGet", program: "winget", can: HOLDS,
        installed: &["winget", "list", "--accept-source-agreements", "--disable-interactivity"],
        updates: &["winget", "upgrade", "--accept-source-agreements", "--disable-interactivity"],
        search: &["winget", "search", "--query", "{q}", "--accept-source-agreements", "--disable-interactivity"],
        install: &["winget", "install", "--id", "{id}", "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"], exact: &["winget", "install", "--id", "{id}", "--exact", "--version", "{version}", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"],
        update: &["winget", "upgrade", "--id", "{id}", "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"],
        update_all: &["winget", "upgrade", "--all", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"],
        remove: &["winget", "uninstall", "--id", "{id}", "--exact", "--silent", "--disable-interactivity"], held: &["winget", "pin", "list", "--disable-interactivity"], hold: &["winget", "pin", "add", "--id", "{id}", "--exact", "--disable-interactivity", "--accept-source-agreements"], unhold: &["winget", "pin", "remove", "--id", "{id}", "--exact", "--disable-interactivity"], info: &["winget", "show", "--id", "{id}", "--exact", "--accept-source-agreements", "--disable-interactivity"], parse: winget, ..NONE },
    Tool { id: "scoop", name: "Scoop", program: "scoop", can: &[Search, List, Updates, Install, Update, Remove, Info, Hold, Refresh],
        installed: &["scoop", "list"], updates: &["scoop", "status"], search: &["scoop", "search", "{q}"],
        install: &["scoop", "install", "{id}"], update: &["scoop", "update", "{id}"], update_all: &["scoop", "update", "*"],
        remove: &["scoop", "uninstall", "{id}"], purge: &["scoop", "uninstall", "--purge", "{id}"], held: &["scoop", "list"], hold: &["scoop", "hold", "{id}"], unhold: &["scoop", "unhold", "{id}"], info: &["scoop", "info", "{id}"], refresh: &["scoop", "update"], parse: scoop, ..NONE },
    Tool { id: "choco", name: "Chocolatey", program: "choco", can: HOLDS, admin: true, ok: &[2],
        installed: &["choco", "list", "-r"], updates: &["choco", "outdated", "-r"], search: &["choco", "search", "{q}", "-r"],
        install: &["choco", "install", "{id}", "-y"], exact: &["choco", "install", "{id}", "--version", "{version}", "-y"], update: &["choco", "upgrade", "{id}", "-y"], update_all: &["choco", "upgrade", "all", "-y"],
        remove: &["choco", "uninstall", "{id}", "-y"], held: &["choco", "pin", "list", "-r"], hold: &["choco", "pin", "add", "-n={id}"], unhold: &["choco", "pin", "remove", "-n={id}"], info: &["choco", "info", "{id}"], parse: choco, ..NONE },
    Tool { id: "cargo", name: "Cargo", kind: Kind::Dev, program: "cargo", can: &[Search, List, Install, Update, Remove, Info],
        installed: &["cargo", "install", "--list"], search: &["cargo", "search", "--limit", "50", "--", "{q}"],
        install: &["cargo", "install", "--locked", "--", "{id}"], exact: &["cargo", "install", "--locked", "--", "{id}@{version}"], update: &["cargo", "install", "--locked", "--", "{id}"],
        remove: &["cargo", "uninstall", "--", "{id}"], info: &["cargo", "info", "{id}"], parse: cargo, ..NONE },
    Tool { id: "npm", name: "npm", kind: Kind::Dev, program: "npm", can: FULL, ok: &[1],
        installed: &["npm", "ls", "-g", "--json", "--depth=0"], updates: &["npm", "outdated", "-g", "--json"],
        search: &["npm", "search", "--json", "--", "{q}"], install: &["npm", "install", "-g", "--", "{id}"], exact: &["npm", "install", "-g", "--", "{id}@{version}"],
        update: &["npm", "install", "-g", "--", "{id}@latest"], update_all: &["npm", "update", "-g"],
        remove: &["npm", "uninstall", "-g", "--", "{id}"], info: &["npm", "view", "{id}"], parse: npm, ..NONE },
    Tool { id: "pipx", name: "pipx", kind: Kind::Dev, program: "pipx", can: &[List, Install, Update, Remove],
        installed: &["pipx", "list", "--json"], install: &["pipx", "install", "{id}"], exact: &["pipx", "install", "{id}=={version}"], update: &["pipx", "upgrade", "{id}"],
        update_all: &["pipx", "upgrade-all"], remove: &["pipx", "uninstall", "{id}"], parse: pipx, ..NONE },
    Tool { id: "docker", name: "Docker Hub", kind: Kind::Servers, program: "docker", can: &[Search, List, Install, Update, Remove],
        installed: &["docker", "image", "ls", "--format", "{{json .}}"], search: &["docker", "search", "--format", "{{json .}}", "--limit", "50", "--", "{q}"],
        install: &["docker", "pull", "--", "{id}"], update: &["docker", "pull", "--", "{id}"],
        remove: &["docker", "image", "rm", "--", "{id}"], parse: docker, ..NONE },
];

impl Tool {
    fn plan(&self, t: &[&str], id: &str, origin: &str, q: &str) -> R<Plan> {
        let (program, rest) = t.split_first().ok_or(Error::Unsupported)?;
        let args: Vec<String> = rest
            .iter()
            .filter(|a| !(**a == "{origin}" && origin.is_empty()))
            // Docker's own "{{json .}}" stays as it is.
            .map(|a| {
                if a.contains("{{") {
                    a.to_string()
                } else {
                    a.replace("{id}", id).replace("{origin}", origin).replace("{q}", q)
                }
            })
            .collect();
        Ok(Plan { program: program.to_string(), args, admin: false, ok: self.ok.to_vec() })
    }
}

impl Source for Tool {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn kind(&self) -> Kind {
        self.kind
    }
    fn program(&self) -> &'static str {
        self.program
    }
    fn can(&self) -> &'static [Can] {
        self.can
    }
    fn query(&self, q: &Query) -> R<Plan> {
        match q {
            Query::Installed => self.plan(self.installed, "", "", ""),
            Query::Updates => self.plan(self.updates, "", "", ""),
            Query::Search(w) => {
                let w = clean_words(w);
                if w.is_empty() {
                    return Err(Error::Failed("Type something to search for.".into()));
                }
                self.plan(self.search, "", "", &w)
            }
            Query::Info(id) => self.plan(self.info, check_id(id)?, "", ""),
            Query::Held => self.plan(self.held, "", "", ""),
        }
    }
    fn parse(&self, q: &Query, out: &str) -> R<Vec<Package>> {
        match q {
            Query::Held => Ok(held(self.id, out)),
            // One package, with the tool's own words as its description. App::details reads it.
            Query::Info(id) => Ok(vec![Package { summary: out.trim().into(), ..pkg(self.id, id, id, "") }]),
            _ => (self.parse)(self.id, q, out),
        }
    }
    fn act(&self, a: &Action) -> R<Plan> {
        let mut p = match a {
            Action::Install { id, origin } => {
                if !origin.is_empty() {
                    check_id(origin)?;
                }
                self.plan(self.install, check_id(id)?, origin, "")
            }
            Action::Exact { id, origin, version } => {
                if !origin.is_empty() {
                    check_id(origin)?;
                }
                let t: Vec<String> = self.exact.iter().map(|a| a.replace("{version}", version)).collect();
                let t: Vec<&str> = t.iter().map(String::as_str).collect();
                check_version(version)?;
                self.plan(&t, check_id(id)?, origin, "")
            }
            Action::Update { id } => self.plan(self.update, check_id(id)?, "", ""),
            Action::Refresh => self.plan(self.refresh, "", "", ""),
            Action::UpdateAll => self.plan(self.update_all, "", "", ""),
            Action::Remove { id, purge } => {
                let t = if *purge && !self.purge.is_empty() { self.purge } else { self.remove };
                self.plan(t, check_id(id)?, "", "")
            }
            Action::Hold { id, on } => {
                self.plan(if *on { self.hold } else { self.unhold }, check_id(id)?, "", "")
            }
        }?;
        p.admin = self.admin;
        p.ok = vec![];
        Ok(p)
    }
    fn admin(&self) -> bool {
        self.admin
    }
    fn exact(&self) -> bool {
        // Flatpak names builds instead of versions; the engine asks for those itself.
        !self.exact.is_empty() || self.id == "flatpak"
    }
}

/// Everything from several sources with one password. Only fixed commands from the table above end up
/// in it, never a name or anything else from outside.
pub fn together(ids: &[&str]) -> R<Plan> {
    let mut script = String::from("bad=0\n");
    let l: Vec<&Tool> =
        TOOLS.iter().filter(|t| t.admin && !t.update_all.is_empty() && ids.contains(&t.id)).collect();
    if l.is_empty() {
        return Err(Error::Unsupported);
    }
    for t in l {
        let line: Vec<String> = t.update_all.iter().map(|a| format!("'{a}'")).collect();
        script += &format!("echo '== {} =='\n{} || bad=1\n", t.name, line.join(" "));
    }
    script += "exit $bad\n";
    Ok(Plan::new("sh", &["-c", &script]).admin())
}

pub fn all() -> impl Iterator<Item = &'static dyn Source> {
    TOOLS.iter().map(|t| t as &dyn Source)
}

pub fn get(id: &str) -> Option<&'static dyn Source> {
    all().find(|s| s.id() == id)
}

// ---- readers, one per tool ----

fn pkg(source: &str, id: &str, name: &str, version: &str) -> Package {
    Package {
        source: source.into(),
        id: id.trim().into(),
        name: name.trim().into(),
        version: version.trim().into(),
        ..Default::default()
    }
}

/// Names of packages kept on their version.
fn held(src: &str, out: &str) -> Vec<Package> {
    let l: Vec<String> = match src {
        "flatpak" => out
            .lines()
            .map(|l| l.trim().trim_start_matches("app/").split('/').next().unwrap_or("").to_string())
            .filter(|l| l.contains('.') && !l.contains(' '))
            .collect(),
        "snap" => out
            .lines()
            .filter(|l| l.split_whitespace().last().is_some_and(|n| n.split(',').any(|x| x == "held")))
            .filter_map(|l| l.split_whitespace().next().map(String::from))
            .collect(),
        "winget" => table(out, "Name")
            .iter()
            .filter_map(|r| r.get("Id").cloned())
            .filter(|i| check_id(i).is_ok())
            .collect(),
        "scoop" => out
            .lines()
            .filter(|l| l.contains("Held package"))
            .filter_map(|l| l.split_whitespace().next().map(String::from))
            .collect(),
        "choco" => out.lines().filter_map(|l| l.split_once('|').map(|x| x.0.to_string())).collect(),
        _ => out.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
    };
    l.iter().map(|n| Package { held: true, ..pkg(src, n, n, "") }).collect()
}

fn json(out: &str) -> R<Value> {
    if out.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(out).map_err(|e| Error::Unreadable(e.to_string()))
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn flatpak(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    Ok(out
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            // "No matches found" and other messages have no columns.
            if c.len() < 4 {
                return None;
            }
            let mut p = pkg(src, c[0], c[1], c[2]);
            p.origin = c[3].split(',').next().unwrap_or("").trim().into();
            p.summary = c.get(4).unwrap_or(&"").trim().into();
            if *q == Query::Updates {
                p.new_version = std::mem::take(&mut p.version);
                p.size = std::mem::take(&mut p.summary).replace('\u{a0}', " ");
            }
            Some(p)
        })
        .collect())
}

fn snap(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    let mut lines = out.lines().skip_while(|l| !l.starts_with("Name "));
    if lines.next().is_none() {
        return Ok(vec![]);
    }
    Ok(lines
        .filter_map(|l| {
            let c: Vec<&str> = l.split_whitespace().collect();
            if c.len() < 4 {
                return None;
            }
            let mut p = pkg(src, c[0], c[0], c[1]);
            match q {
                Query::Installed => {
                    // Bases and snapd itself are parts, not apps.
                    if matches!(c.last(), Some(n) if n.split(',').any(|n| n == "base" || n == "snapd")) {
                        return None;
                    }
                    p.origin = c.get(3).unwrap_or(&"").to_string();
                }
                Query::Updates => p.new_version = std::mem::take(&mut p.version),
                _ => p.summary = c.get(4..).unwrap_or(&[]).join(" "),
            }
            Some(p)
        })
        .collect())
}

fn apt(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    Ok(out
        .lines()
        .filter_map(|l| match q {
            Query::Installed => {
                let c: Vec<&str> = l.split('\t').collect();
                (c.len() >= 4 && c[0].chars().nth(1) == Some('i'))
                    .then(|| Package { summary: c[3].into(), ..pkg(src, c[1], c[1], c[2]) })
            }
            // name/suite,suite 2.0 amd64 [upgradable from: 1.0]
            Query::Updates => {
                let (name, rest) = l.split_once('/')?;
                let mut w = rest.split_whitespace();
                let (suite, new) = (w.next()?, w.next()?);
                let old = l.split_once("[upgradable from: ")?.1.trim_end_matches(']');
                let origin = suite.split(',').next().unwrap_or("").to_string();
                Some(Package { new_version: new.into(), origin, ..pkg(src, name, name, old) })
            }
            _ => l.split_once(" - ").map(|(n, d)| Package { summary: d.into(), ..pkg(src, n, n, "") }),
        })
        .collect())
}

fn rpm_list(src: &str, out: &str) -> Vec<Package> {
    out.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() == 3).then(|| Package { summary: c[2].into(), ..pkg(src, c[0], c[0], c[1]) })
        })
        .collect()
}

fn strip_arch(n: &str) -> &str {
    match n.rsplit_once('.') {
        Some((b, "x86_64" | "aarch64" | "noarch" | "i686" | "ppc64le" | "s390x" | "riscv64")) => b,
        _ => n,
    }
}

fn dnf(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    Ok(match q {
        Query::Installed => rpm_list(src, out),
        Query::Updates => out
            .lines()
            // After this heading come packages that would be replaced, not updated.
            .take_while(|l| !l.to_lowercase().starts_with("obsoleting"))
            .filter_map(|l| {
                let c: Vec<&str> = l.split_whitespace().collect();
                if c.len() != 3 || strip_arch(c[0]) == c[0] {
                    return None;
                }
                let n = strip_arch(c[0]);
                Some(Package { new_version: c[1].into(), origin: c[2].into(), ..pkg(src, n, n, "") })
            })
            .collect(),
        // dnf 4 writes "name.arch : text", dnf 5 writes " name.arch<tab>text".
        _ => out
            .lines()
            .filter_map(|l| {
                let (n, d) = l.split_once('\t').or_else(|| l.split_once(" : "))?;
                let (full, n) = (n.trim(), strip_arch(n.trim()));
                (full != n && !n.contains(' '))
                    .then(|| Package { summary: d.trim().into(), ..pkg(src, n, n, "") })
            })
            .collect(),
    })
}

fn zypper(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    if *q == Query::Installed {
        return Ok(rpm_list(src, out));
    }
    let mut rows =
        out.lines().filter(|l| l.contains('|')).map(|l| l.split('|').map(str::trim).collect::<Vec<_>>());
    let Some(h) = rows.next() else { return Ok(vec![]) };
    let col = |n: &str| h.iter().position(|c| *c == n);
    let name = col("Name").ok_or_else(|| Error::Unreadable("zypper's table has no Name column".into()))?;
    let at = |r: &[&str], i: Option<usize>| i.and_then(|i| r.get(i)).unwrap_or(&"").to_string();
    Ok(rows
        .filter(|r| r.len() == h.len())
        .map(|r| Package {
            summary: at(&r, col("Summary")),
            new_version: at(&r, col("Available Version")),
            origin: at(&r, col("Repository")),
            ..pkg(src, r[name], r[name], &at(&r, col("Current Version")))
        })
        .collect())
}

fn pacman(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    if let Query::Search(_) = q {
        let mut v: Vec<Package> = vec![];
        for l in out.lines() {
            if l.starts_with(char::is_whitespace) {
                if let Some(p) = v.last_mut() {
                    p.summary = l.trim().into();
                }
            } else if let Some((repo, rest)) = l.split_once('/') {
                let mut w = rest.split_whitespace();
                if let (Some(n), Some(ver)) = (w.next(), w.next()) {
                    v.push(Package { origin: repo.into(), ..pkg(src, n, n, ver) });
                }
            }
        }
        return Ok(v);
    }
    Ok(out
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split_whitespace().collect();
            match (q, c.as_slice()) {
                (Query::Installed, [n, v]) => Some(pkg(src, n, n, v)),
                // "[ignored]" at the end means it is held back.
                (Query::Updates, [n, old, "->", new]) => {
                    Some(Package { new_version: new.to_string(), ..pkg(src, n, n, old) })
                }
                _ => None,
            }
        })
        .collect())
}

/// Splits "font-noto-1.2_p3-r0" into its name and version.
fn apk_name(s: &str) -> Option<(&str, &str)> {
    let r = s.rfind("-r")?;
    let v = s[..r].rfind('-')?;
    s[v + 1..].starts_with(|c: char| c.is_ascii_digit()).then(|| (&s[..v], &s[v + 1..]))
}

fn apk(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    Ok(out
        .lines()
        .filter_map(|l| {
            let (n, v) = apk_name(l.split_whitespace().next()?)?;
            let mut p = pkg(src, n, n, v);
            match q {
                Query::Updates => {
                    let old = l.split_once("[upgradable from: ")?.1.trim_end_matches(']');
                    p.new_version = v.into();
                    p.version = apk_name(old)?.1.into();
                }
                Query::Search(_) => {
                    p.summary = l.split_once(" - ").map(|x| x.1.trim().into()).unwrap_or_default()
                }
                _ => {}
            }
            Some(p)
        })
        .collect())
}

fn brew(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    if *q == Query::Updates {
        let v = json(out)?;
        return Ok(["formulae", "casks"]
            .iter()
            .flat_map(|k| v[k].as_array().cloned().unwrap_or_default())
            .filter(|f| !f["pinned"].as_bool().unwrap_or(false))
            .map(|f| {
                let old = f["installed_versions"]
                    .as_array()
                    .and_then(|a| a.last())
                    .and_then(Value::as_str)
                    .unwrap_or("");
                Package {
                    new_version: s(&f, "current_version").into(),
                    ..pkg(src, s(&f, "name"), s(&f, "name"), old)
                }
            })
            .collect());
    }
    Ok(out
        .lines()
        .filter(|l| !l.starts_with("==>") && !l.trim().is_empty())
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let n = w.next()?;
            Some(pkg(src, n, n, if *q == Query::Installed { w.last().unwrap_or("") } else { "" }))
        })
        .collect())
}

fn fwupd(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    let v = json(out)?;
    Ok(v["Devices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| !s(d, "DeviceId").is_empty() && !s(d, "Version").is_empty())
        .map(|d| {
            let mut p = pkg(src, s(d, "DeviceId"), s(d, "Name"), s(d, "Version"));
            p.origin = s(d, "Vendor").into();
            if *q == Query::Updates {
                p.new_version = s(&d["Releases"][0], "Version").into();
                p.summary = s(&d["Releases"][0], "Summary").into();
            }
            p
        })
        .collect())
}

/// One entry per screen cell: Chinese, Japanese, Korean and emoji take two, and tables line up by cells.
fn cells(l: &str) -> Vec<char> {
    let wide = |c: char| matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD);
    l.chars().flat_map(|c| [Some(c), wide(c).then_some('\0')]).flatten().collect()
}

/// Reads tables whose columns start where their headings start.
fn table(out: &str, first: &str) -> Vec<std::collections::HashMap<String, String>> {
    // winget draws its progress spinner over the same line with carriage returns.
    let lines: Vec<&str> =
        out.lines().map(|l| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or("")).collect();
    let Some(h) = lines.iter().position(|l| l.trim_start().starts_with(first)) else { return vec![] };
    let head = cells(lines[h]);
    // PowerShell underlines each heading, which also finds headings of two words ("Latest Version").
    // winget draws one long line, so there the headings themselves mark the columns.
    let under: Vec<char> = lines.get(h + 1).unwrap_or(&"").chars().collect();
    let runs =
        |l: &[char]| (0..l.len()).filter(|&i| l[i] != ' ' && (i == 0 || l[i - 1] == ' ')).collect::<Vec<_>>();
    let starts = Some(runs(&under))
        .filter(|r| r.len() > 1 && under.iter().all(|c| " -".contains(*c)))
        .unwrap_or_else(|| runs(&head));
    let cols: Vec<(usize, String)> = starts
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let b = starts.get(i + 1).copied().unwrap_or(head.len()).min(head.len());
            (a, head.get(a..b).unwrap_or(&[]).iter().collect::<String>().trim().to_string())
        })
        .collect();
    lines[h + 1..]
        .iter()
        .skip_while(|l| l.trim().is_empty() || l.trim_start().starts_with('-'))
        .take_while(|l| !l.trim().is_empty())
        .map(|l| {
            let c = cells(l);
            cols.iter()
                .enumerate()
                .map(|(i, (a, n))| {
                    let b = cols.get(i + 1).map_or(c.len(), |x| x.0).min(c.len());
                    (
                        n.clone(),
                        c.get(*a..b.max(*a).min(c.len()))
                            .unwrap_or(&[])
                            .iter()
                            .filter(|c| **c != '\0')
                            .collect::<String>()
                            .trim()
                            .to_string(),
                    )
                })
                .collect()
        })
        .collect()
}

fn winget(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    let get = |r: &std::collections::HashMap<String, String>, k: &str| r.get(k).cloned().unwrap_or_default();
    Ok(table(out, "Name")
        .iter()
        // The closing line, such as "3 upgrades available.", has no Id. Cut ids end with an ellipsis.
        .filter(|r| check_id(&get(r, "Id")).is_ok() && !get(r, "Version").is_empty())
        .filter(|r| *q != Query::Updates || !get(r, "Available").is_empty())
        .map(|r| Package {
            new_version: if *q == Query::Updates { get(r, "Available") } else { String::new() },
            origin: get(r, "Source"),
            ..pkg(src, &get(r, "Id"), &get(r, "Name"), &get(r, "Version"))
        })
        .collect())
}

fn scoop(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    let get = |r: &std::collections::HashMap<String, String>, k: &str| r.get(k).cloned().unwrap_or_default();
    Ok(table(out, "Name")
        .iter()
        .filter(|r| check_id(&get(r, "Name")).is_ok())
        .filter_map(|r| {
            let n = get(r, "Name");
            if *q == Query::Updates {
                let (old, new) = (get(r, "Installed Version"), get(r, "Latest Version"));
                return (!new.is_empty()).then(|| Package { new_version: new, ..pkg(src, &n, &n, &old) });
            }
            Some(Package { origin: get(r, "Source"), ..pkg(src, &n, &n, &get(r, "Version")) })
        })
        .collect())
}

fn choco(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    Ok(out
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.trim().split('|').collect();
            match (q, c.as_slice()) {
                (Query::Updates, [n, old, new, pinned]) if *pinned != "true" && old != new => {
                    Some(Package { new_version: new.to_string(), ..pkg(src, n, n, old) })
                }
                (Query::Installed | Query::Search(_), [n, v]) => Some(pkg(src, n, n, v)),
                _ => None,
            }
        })
        .collect())
}

fn cargo(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    Ok(out
        .lines()
        .filter_map(|l| {
            if *q == Query::Installed {
                // "name v1.2.3:" or "name v1.2.3 (/path):"; the tools it holds are indented below.
                if l.starts_with(' ') {
                    return None;
                }
                let mut w = l.trim_end_matches(':').split_whitespace();
                let (n, v) = (w.next()?, w.next()?.strip_prefix('v')?);
                return Some(pkg(src, n, n, v));
            }
            let (n, rest) = l.split_once(" = \"")?;
            let (v, d) = rest.split_once('"')?;
            Some(Package { summary: d.trim().trim_start_matches('#').trim().into(), ..pkg(src, n, n, v) })
        })
        .collect())
}

fn npm(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    let v = json(out)?;
    if let Query::Search(_) = q {
        return Ok(v
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Package {
                summary: s(p, "description").into(),
                ..pkg(src, s(p, "name"), s(p, "name"), s(p, "version"))
            })
            .collect());
    }
    let map = if *q == Query::Installed { &v["dependencies"] } else { &v };
    Ok(map
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, d)| d.is_object())
        .map(|(n, d)| match q {
            Query::Updates => {
                Package { new_version: s(d, "latest").into(), ..pkg(src, n, n, s(d, "current")) }
            }
            _ => pkg(src, n, n, s(d, "version")),
        })
        .collect())
}

fn pipx(src: &str, _: &Query, out: &str) -> R<Vec<Package>> {
    let v = json(out)?;
    Ok(v["venvs"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(n, d)| pkg(src, n, n, s(&d["metadata"]["main_package"], "package_version")))
        .collect())
}

fn docker(src: &str, q: &Query, out: &str) -> R<Vec<Package>> {
    out.lines()
        .filter(|l| !l.trim().is_empty())
        .map(json)
        .filter_map(|v| {
            let v = match v {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            };
            Some(Ok(if let Query::Search(_) = q {
                let n = s(&v, "Name");
                let short = n.rsplit('/').next().unwrap_or(n);
                Package { summary: s(&v, "Description").trim().into(), ..pkg(src, n, short, "") }
            } else {
                let (r, t) = (s(&v, "Repository"), s(&v, "Tag"));
                // Leftover layers have no name.
                if r == "<none>" || t == "<none>" {
                    return None;
                }
                pkg(src, &format!("{r}:{t}"), r.rsplit('/').next().unwrap_or(r), t)
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(id: &str, q: Query, out: &str) -> Vec<Package> {
        get(id).unwrap().parse(&q, out).unwrap()
    }
    fn find() -> Query {
        Query::Search("x".into())
    }
    fn short(v: &[Package]) -> Vec<(&str, &str, &str)> {
        v.iter().map(|p| (p.id.as_str(), p.version.as_str(), p.new_version.as_str())).collect()
    }

    // All output below has the tools' real layout with made-up packages.

    #[test]
    fn reads_flatpak() {
        let v = read(
            "flatpak",
            Query::Installed,
            "org.example.Pigment\tPigment\t4.2.1\tflathub\norg.example.NoVer\tNo Version\t\tflathub\n",
        );
        assert_eq!(short(&v), [("org.example.Pigment", "4.2.1", ""), ("org.example.NoVer", "", "")]);
        assert_eq!(v[0].origin, "flathub");
        assert_eq!(
            short(&read("flatpak", Query::Updates, "org.example.Pigment\tPigment\t4.3\tflathub\n")),
            [("org.example.Pigment", "", "4.3")]
        );
        let v = read("flatpak", find(), "org.example.Pigment\tPigment\t4.3\tflathub,fedora\tPaint things\n");
        assert_eq!((v[0].origin.as_str(), v[0].summary.as_str()), ("flathub", "Paint things"));
        assert!(read("flatpak", find(), "No matches found\n").is_empty());
    }

    #[test]
    fn reads_snap() {
        let list = "Name     Version    Rev   Tracking       Publisher      Notes\ncore24   20261022   2307  latest/stable  canonical**    base\npigment  4.2.1      12    latest/stable  atelier        -\n";
        assert_eq!(short(&read("snap", Query::Installed, list)), [("pigment", "4.2.1", "")]);
        let up =
            "Name     Version  Rev  Size   Publisher  Notes\npigment  4.3      13   70MB   atelier    -\n";
        assert_eq!(short(&read("snap", Query::Updates, up)), [("pigment", "", "4.3")]);
        assert!(read("snap", Query::Updates, "All snaps up to date.\n").is_empty());
        let f = "Name     Version  Publisher  Notes  Summary\npigment  4.3      atelier    -      Paint with real brushes\n";
        assert_eq!(read("snap", find(), f)[0].summary, "Paint with real brushes");
    }

    #[test]
    fn reads_apt() {
        let l = "ii \tpigment\t3.9-1\tPaint things\nhi \theld\t1.0\tKept\nrc \tgone\t1.0\tRemoved, settings kept\n";
        assert_eq!(short(&read("apt", Query::Installed, l)), [("pigment", "3.9-1", ""), ("held", "1.0", "")]);
        let u = "Listing...\npigment/resolute-updates,resolute-security 4.0-1ubuntu2 amd64 [upgradable from: 3.9-1]\n";
        let v = read("apt", Query::Updates, u);
        assert_eq!(short(&v), [("pigment", "3.9-1", "4.0-1ubuntu2")]);
        assert_eq!(v[0].origin, "resolute-updates");
        assert_eq!(
            read("apt", find(), "pigment - paint - with brushes\n")[0].summary,
            "paint - with brushes"
        );
    }

    #[test]
    fn reads_dnf_and_zypper() {
        assert_eq!(
            short(&read("dnf", Query::Installed, "pigment\t4.2-1.fc43\tPaint\n")),
            [("pigment", "4.2-1.fc43", "")]
        );
        let u = "\npigment.x86_64      4.3-1.fc43      updates\npython3.14.noarch   3.14.2-1.fc43   updates\nObsoleting Packages\nold.x86_64  1-1  updates\n";
        assert_eq!(
            short(&read("dnf", Query::Updates, u)),
            [("pigment", "", "4.3-1.fc43"), ("python3.14", "", "3.14.2-1.fc43")]
        );
        assert_eq!(
            short(&read("dnf", find(), "=== Name Matched: pig ===\npigment.x86_64 : Paint things\n")),
            [("pigment", "", "")]
        );
        assert_eq!(
            read("dnf", find(), "Matched fields: name\n pigment.x86_64\tPaint things\n")[0].summary,
            "Paint things"
        );
        let z = "S | Repository | Name    | Current Version | Available Version | Arch\n--+------------+---------+-----------------+-------------------+-------\nv | Main       | pigment | 4.2-1.1         | 4.3-1.1           | x86_64\n";
        assert_eq!(short(&read("zypper", Query::Updates, z)), [("pigment", "4.2-1.1", "4.3-1.1")]);
        assert_eq!(read("zypper", find(), "S | Name    | Summary | Type\n--+---------+---------+--------\n  | pigment | Paint   | package\n")[0].summary, "Paint");
    }

    #[test]
    fn reads_pacman_and_apk() {
        assert_eq!(short(&read("pacman", Query::Installed, "pigment 4.2-1\n")), [("pigment", "4.2-1", "")]);
        assert_eq!(
            short(&read("pacman", Query::Updates, "pigment 4.2-1 -> 4.3-1\nheld 1-1 -> 2-1 [ignored]\n")),
            [("pigment", "4.2-1", "4.3-1")]
        );
        let v = read("pacman", find(), "extra/pigment 4.3-1 (graphics) [installed]\n    Paint things\n");
        assert_eq!(
            (v[0].origin.as_str(), v[0].version.as_str(), v[0].summary.as_str()),
            ("extra", "4.3-1", "Paint things")
        );
        assert_eq!(
            short(&read(
                "apk",
                Query::Installed,
                "font-pig-2-1.0_p3-r0 x86_64 {font-pig} (OFL) [installed]\n"
            )),
            [("font-pig-2", "1.0_p3-r0", "")]
        );
        assert_eq!(
            short(&read(
                "apk",
                Query::Updates,
                "pigment-4.3-r0 x86_64 {pigment} (GPL) [upgradable from: pigment-4.2-r1]\n"
            )),
            [("pigment", "4.2-r1", "4.3-r0")]
        );
        assert_eq!(read("apk", find(), "pigment-4.3-r0 - Paint things\n")[0].summary, "Paint things");
    }

    #[test]
    fn reads_brew_and_firmware() {
        assert_eq!(short(&read("brew", Query::Installed, "ripfind 14.0 14.1\n")), [("ripfind", "14.1", "")]);
        let j = r#"{"formulae":[{"name":"ripfind","installed_versions":["14.0"],"current_version":"14.1","pinned":false},{"name":"held","installed_versions":["1"],"current_version":"2","pinned":true}],"casks":[]}"#;
        assert_eq!(short(&read("brew", Query::Updates, j)), [("ripfind", "14.0", "14.1")]);
        assert_eq!(
            short(&read("brew", find(), "==> Formulae\nripfind\n\n==> Casks\npigment\n")),
            [("ripfind", "", ""), ("pigment", "", "")]
        );
        let f = r#"{"Devices":[{"Name":"Sample Dock","DeviceId":"abc123","Vendor":"Sample","Version":"1.0","Releases":[{"Version":"1.2","Summary":"Fixes sleep"}]}]}"#;
        assert_eq!(short(&read("fwupd", Query::Updates, f)), [("abc123", "1.0", "1.2")]);
        assert!(read("fwupd", Query::Updates, "").is_empty());
    }

    #[test]
    fn reads_windows_tools() {
        let w = "\r   - \r   \\ \rName             Id               Version  Available Source\r\n-----------------------------------------------------------\r\nPigment ペイント Atelier.Pigment  4.2.1    4.3       winget\r\nBeatgrid         Oddmeter.Beatgr… 1.0      1.1       winget\r\n2 upgrades available.\r\n";
        let v = read("winget", Query::Updates, w);
        assert_eq!(short(&v), [("Atelier.Pigment", "4.2.1", "4.3")]);
        let c = "Installed apps:\n\nName    Version Source Updated             Info\n----    ------- ------ -------             ----\nripfind 14.1    main   2026-12-01 10:00:00\n";
        assert_eq!(short(&read("scoop", Query::Installed, c)), [("ripfind", "14.1", "")]);
        assert_eq!(short(&read("choco", Query::Installed, "pigment|4.2\n")), [("pigment", "4.2", "")]);
        assert_eq!(
            short(&read("choco", Query::Updates, "pigment|4.2|4.3|false\nheld|1|2|true\n")),
            [("pigment", "4.2", "4.3")]
        );
    }

    #[test]
    fn reads_scoop_status() {
        let c = "Scoop is up to date.\n\nName    Installed Version Latest Version Missing Dependencies Info\n----    ----------------- -------------- -------------------- ----\nripfind 14.0.1-nightly.99 14.1\n";
        assert_eq!(short(&read("scoop", Query::Updates, c)), [("ripfind", "14.0.1-nightly.99", "14.1")]);
    }

    #[test]
    fn reads_developer_tools() {
        assert_eq!(
            short(&read(
                "cargo",
                Query::Installed,
                "ripfind v14.1.0:\n    rf\nlocal v0.1.0 (/src/local):\n    local\n"
            )),
            [("ripfind", "14.1.0", ""), ("local", "0.1.0", "")]
        );
        let v = read(
            "cargo",
            find(),
            "ripfind = \"14.1.0\"    # Search files\n... and 9 crates more (use --limit N to see more)\n",
        );
        assert_eq!((v.len(), v[0].summary.as_str()), (1, "Search files"));
        assert!(read("npm", Query::Installed, "{\"name\":\"lib\"}").is_empty());
        assert_eq!(
            short(&read(
                "npm",
                Query::Updates,
                r#"{"@sample/tool":{"current":"1.0.0","wanted":"1.0.0","latest":"2.0.0"}}"#
            )),
            [("@sample/tool", "1.0.0", "2.0.0")]
        );
        assert_eq!(
            short(&read(
                "pipx",
                Query::Installed,
                r#"{"venvs":{"treewalk":{"metadata":{"main_package":{"package_version":"0.9"}}}}}"#
            )),
            [("treewalk", "0.9", "")]
        );
        let d = "{\"Repository\":\"example/photoshelf\",\"Tag\":\"1.128\"}\n{\"Repository\":\"<none>\",\"Tag\":\"<none>\"}\n";
        assert_eq!(short(&read("docker", Query::Installed, d)), [("example/photoshelf:1.128", "1.128", "")]);
    }

    #[test]
    fn reads_held_packages() {
        assert_eq!(
            short(&read(
                "flatpak",
                Query::Held,
                "Masked patterns:\n  org.example.Pigment\n  app/org.example.B/x86_64/stable\n"
            )),
            [("org.example.Pigment", "", ""), ("org.example.B", "", "")]
        );
        assert!(read("flatpak", Query::Held, "No masked patterns\n").is_empty());
        assert_eq!(short(&read("snap", Query::Held, "Name Version Rev Tracking Publisher Notes\npigment 4 1 latest/stable x held\nother 1 1 latest/stable x -\n")), [("pigment", "", "")]);
        assert_eq!(short(&read("apt", Query::Held, "pigment\n")), [("pigment", "", "")]);
        assert_eq!(short(&read("choco", Query::Held, "pigment|4.2\n")), [("pigment", "", "")]);
    }

    #[test]
    fn broken_answers_are_errors_not_empty_lists() {
        assert!(get("npm").unwrap().parse(&Query::Installed, "not json").is_err());
        assert!(get("fwupd").unwrap().parse(&Query::Updates, "{").is_err());
    }

    #[test]
    fn names_cannot_become_options_or_commands() {
        for src in all() {
            for bad in ["", "-y", "--root=/", "a b", "a;b", "$(x)", "../x", "a\nb", "`x`", "a|b"] {
                for a in [
                    Action::Install { id: bad.into(), origin: "".into() },
                    Action::Update { id: bad.into() },
                    Action::Remove { id: bad.into(), purge: true },
                ] {
                    let r = src.act(&a);
                    assert!(matches!(r, Err(Error::BadId(_))), "{} accepted {bad:?}: {r:?}", src.id());
                }
            }
            if let Ok(p) = src.query(&Query::Search("--config=/x".into())) {
                assert!(!p.args.iter().any(|a| a.starts_with("--config")), "{}", src.id());
            }
        }
        assert!(get("flatpak")
            .unwrap()
            .act(&Action::Install { id: "a".into(), origin: "--x".into() })
            .is_err());
    }

    #[test]
    fn declared_abilities_match_the_commands() {
        for t in TOOLS {
            for (c, has) in [
                (Search, !t.search.is_empty()),
                (List, !t.installed.is_empty()),
                (Updates, !t.updates.is_empty()),
                (Install, !t.install.is_empty()),
                (Update, !t.update.is_empty()),
                (Remove, !t.remove.is_empty()),
            ] {
                assert_eq!(t.can.contains(&c), has, "{} {c:?}", t.id);
            }
            assert!(!t.program.is_empty() && TOOLS.iter().filter(|x| x.id == t.id).count() == 1);
        }
    }

    #[test]
    fn plans_are_right() {
        let p =
            get("apt").unwrap().act(&Action::Install { id: "pigment".into(), origin: "".into() }).unwrap();
        assert_eq!(
            (p.program.as_str(), p.args.join(" ").as_str(), p.admin),
            ("apt-get", "-o DPkg::Options::=--force-confdef -o DPkg::Options::=--force-confold -o APT::Status-Fd=1 -o DPkg::Lock::Timeout=900 install -y -- pigment", true)
        );
        let p = get("flatpak")
            .unwrap()
            .act(&Action::Install { id: "org.example.Pigment".into(), origin: "flathub".into() })
            .unwrap();
        assert_eq!(
            (p.args.join(" ").as_str(), p.admin),
            ("install -y --noninteractive flathub org.example.Pigment", false)
        );
        // One package on Arch still updates the whole system.
        assert_eq!(
            get("pacman").unwrap().act(&Action::Update { id: "pigment".into() }).unwrap().args,
            ["-Syu", "--noconfirm"]
        );
        assert_eq!(get("cargo").unwrap().act(&Action::UpdateAll), Err(Error::Unsupported));
        assert_eq!(get("docker").unwrap().query(&Query::Installed).unwrap().args[3], "{{json .}}");
    }
}
