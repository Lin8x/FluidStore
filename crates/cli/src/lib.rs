//! `fluidstore` in a terminal: the same engine as the window, for people who like to type and for
//! servers without a desktop.
mod say;

use fluidstore_core::app::App;
use fluidstore_core::{auto, desktop, fdroid, run};
use say::{bad, bold, dim, good, warn};
use serde_json::{json, Value};
use std::path::PathBuf;

const HELP: &str = "FluidStore: every app source from one place

  fluidstore search <words>          Look in every source
  fluidstore install <name>...       Get apps. Asks which source when there are several
  fluidstore updates                 What can be updated
  fluidstore update [name...]        Update everything, or only these
  fluidstore remove <name>...        Remove apps (--purge: their settings and data too)
  fluidstore list                    What you installed (--all: every system part as well)
  fluidstore info <name>             What a source says about one app
  fluidstore hold | unhold <name>    Keep an app on its version

  fluidstore auto on [--every 12h]   Update by itself. As root it covers the system too
  fluidstore auto [off]              Show or stop that
  fluidstore export [file]           Everything here as one file (--exact: at these versions)
  fluidstore import <file or link>   Get everything from such a file

  fluidstore sources                 What this computer can use
  fluidstore refresh [source]        Get the newest package lists
  fluidstore fluid                   The Fluid apps, and which have updates
  fluidstore tools [category]        Well-known command line tools
  fluidstore open <name>             Open an app
  fluidstore history                 What FluidStore did
  fluidstore log                     Details, for when something went wrong
  fluidstore self-update             Update this command
  fluidstore perms <flatpak id>      What a Flatpak may reach
  fluidstore perm <flatpak id> <name> on|off
  fluidstore remote <name> <address> Add a Flatpak remote

A name can say its source: apt:nginx, docker:postgres, link:owner/project (GitHub).

  -y, --yes        Don't ask. Without a terminal, nothing changes unless you add this
  -v, --verbose    Show everything the package managers print
  --json           The full answer as JSON
  --only a,b       Only these sources
  --exact          With export: exactly these versions";

struct Args {
    words: Vec<String>,
    flags: Vec<String>,
    only: Option<Vec<String>>,
    every: Option<String>,
}

fn read(all: Vec<String>) -> Result<Args, String> {
    let mut a = Args { words: vec![], flags: vec![], only: None, every: None };
    let mut it = all.into_iter();
    while let Some(w) = it.next() {
        match w.as_str() {
            "--only" => {
                a.only = Some(
                    it.next()
                        .ok_or("--only needs a source, such as --only apt")?
                        .split(',')
                        .map(String::from)
                        .collect(),
                )
            }
            "--every" => a.every = Some(it.next().ok_or("--every needs a time, such as 6h or 2d")?),
            "-y" => a.flags.push("--yes".into()),
            "-v" => a.flags.push("--verbose".into()),
            "-h" | "--help" => a.words.insert(0, "help".into()),
            "-V" | "--version" => a.words.insert(0, "version".into()),
            f if f.starts_with("--") => {
                const KNOWN: &[&str] = &["--yes", "--verbose", "--json", "--purge", "--all", "--exact"];
                if !KNOWN.contains(&f) {
                    return Err(format!("There is no option {f}. See: fluidstore help"));
                }
                a.flags.push(w);
            }
            _ => a.words.push(w),
        }
    }
    Ok(a)
}

/// Where it remembers things: the same place as the window, so both know the same apps.
fn data() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("FLUIDSTORE_DATA") {
        return Some(d.into());
    }
    if cfg!(windows) {
        return Some(PathBuf::from(std::env::var_os("APPDATA")?).join("io.github.lin8x.fluidstore"));
    }
    if run::is_root() {
        return Some("/var/lib/fluidstore".into());
    }
    Some(desktop::data_home()?.join("io.github.lin8x.fluidstore"))
}

pub fn run(all: Vec<String>) -> i32 {
    if all.iter().any(|x| x == "--background") {
        App::in_terminal(data().map(|d| d.join("store.json"))).background();
        return 0;
    }
    let a = match read(all) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let app = App::in_terminal(data().map(|d| d.join("store.json")));
    let c = Cli { app, a };
    match c.go() {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            eprintln!("{} {e}", bad("Error:"));
            1
        }
    }
}

type R<T> = Result<T, String>;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
fn key(p: &Value) -> String {
    format!("{}:{}", s(p, "source"), s(p, "id"))
}
/// "nginx" for "nginx:amd64".
fn plain(id: &str) -> &str {
    id.split(':').next().unwrap_or(id)
}

/// "6h", "2d", "1w" or a plain number of hours.
fn hours(t: &str) -> R<u64> {
    let (n, unit) = t.split_at(t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len()));
    let each = match unit {
        "" | "h" => 1,
        "d" => 24,
        "w" => 168,
        _ => 0,
    };
    n.parse::<u64>()
        .ok()
        .map(|n| n.saturating_mul(each))
        .filter(|n| (1..=1440).contains(n))
        .ok_or_else(|| format!("\"{t}\" isn't a time. Use 6h, 2d or 1w, at most 60 days."))
}

/// Does what is installed answer to this name?
fn answers(p: &Value, name: &str) -> bool {
    if let Some((src, id)) = name.split_once(':') {
        if s(p, "source") == src {
            return s(p, "id") == id || plain(s(p, "id")) == id;
        }
    }
    let n = name.to_lowercase();
    s(p, "id").to_lowercase() == n
        || plain(s(p, "id")).to_lowercase() == n
        || s(p, "name").to_lowercase() == n
}

struct Cli {
    app: App,
    a: Args,
}

impl Cli {
    fn has(&self, f: &str) -> bool {
        self.a.flags.iter().any(|x| x == f)
    }
    fn w(&self, i: usize) -> &str {
        self.a.words.get(i).map_or("", String::as_str)
    }
    fn call(&self, cmd: &str, mut v: Value) -> R<Value> {
        if let Some(o) = &self.a.only {
            v["only"] = json!(o);
        }
        self.app.call(cmd, &v).map_err(|e| e.to_string())
    }
    fn names(&self) -> &[String] {
        self.a.words.get(1..).unwrap_or(&[])
    }

    /// True when it may go ahead: they said --yes, or say yes now.
    fn may(&self, question: &str) -> bool {
        if self.has("--yes") {
            return true;
        }
        if say::asks() {
            return say::yes(question);
        }
        println!("Nothing changed. Add --yes to do it.");
        false
    }

    fn go(&self) -> R<bool> {
        let json_out = self.has("--json");
        let show = |v: &Value| println!("{v:#}");
        match self.w(0) {
            "" | "help" => println!("{HELP}"),
            "version" => println!("fluidstore {}", env!("CARGO_PKG_VERSION")),
            "search" | "find" => {
                let v = self.call("search", json!({ "q": self.names().join(" ") }))?;
                if json_out {
                    show(&v)
                } else {
                    self.found(&v)
                }
            }
            "installed" | "list" => {
                let v = self.call("installed", json!({}))?;
                if json_out {
                    show(&v)
                } else {
                    self.installed(&v)
                }
            }
            "updates" => {
                let v = self.updates()?;
                if json_out {
                    show(&v)
                } else {
                    self.offered(&v)
                }
            }
            "install" | "get" | "add" => return self.install(),
            "remove" | "uninstall" => return self.remove(),
            "update" | "upgrade" => return self.update(),
            "update-all" => {
                let only = self.w(1).to_string();
                return self.apply(
                    vec![json!({ "source": only, "action": "update-all", "name": only })],
                    "Update all of it?",
                );
            }
            "info" | "show" => {
                let (src, id, origin) = self.one(self.names())?;
                let v = self.call("details", json!({ "source": src, "id": id, "origin": origin }))?;
                if json_out {
                    show(&v)
                } else {
                    self.details(&src, &id, &v)
                }
            }
            "sources" => {
                let v = self.call("sources", json!({}))?;
                if json_out {
                    show(&v)
                } else {
                    let (on, off): (Vec<Value>, Vec<Value>) =
                        list(&v).into_iter().partition(|x| x["ready"] == true);
                    let r: Vec<Vec<String>> = on
                        .iter()
                        .map(|x| {
                            vec![
                                s(x, "id").into(),
                                s(x, "name").into(),
                                if x["admin"] == true && !run::is_root() {
                                    if cfg!(windows) {
                                        "needs an administrator"
                                    } else {
                                        "asks for your password"
                                    }
                                    .into()
                                } else {
                                    String::new()
                                },
                            ]
                        })
                        .collect();
                    say::table(&r, &[12, 24, 40]);
                    println!("\nAlso: link (GitHub projects), fluid (the Fluid apps)");
                    println!(
                        "{}",
                        dim(&format!(
                            "Not on this computer: {}",
                            off.iter().map(|x| s(x, "name").to_string()).collect::<Vec<_>>().join(", ")
                        ))
                    );
                }
            }
            "refresh" => {
                let l: Vec<String> = match self.w(1) {
                    "" => list(&self.call("sources", json!({}))?)
                        .iter()
                        .filter(|x| x["ready"] == true && list(&x["can"]).iter().any(|c| c == "refresh"))
                        .map(|x| s(x, "id").to_string())
                        .collect(),
                    one => vec![one.into()],
                };
                return self.apply(
                    l.iter()
                        .map(|x| json!({ "source": x, "action": "refresh", "name": format!("{x}'s list") }))
                        .collect(),
                    "",
                );
            }
            "hold" | "unhold" => {
                let on = self.w(0) == "hold";
                let l = if self.old_way() {
                    vec![json!({ "source": self.w(1), "id": self.w(2), "name": self.w(2) })]
                } else {
                    self.mine(self.names())?
                };
                if !self.may(&format!(
                    "{} {}?",
                    if on { "Hold" } else { "Let go of" },
                    l.iter().map(|p| s(p, "name")).collect::<Vec<_>>().join(", ")
                )) {
                    return Ok(false);
                }
                for p in &l {
                    self.call("hold", json!({ "source": p["source"], "id": p["id"], "on": on }))?;
                    eprintln!(
                        "{} {} {}",
                        good("✓"),
                        s(p, "name"),
                        if on { "stays on its version" } else { "gets updates again" }
                    );
                }
            }
            "open" => {
                let (src, id) = if self.old_way() {
                    (self.w(1).to_string(), self.w(2).to_string())
                } else {
                    let p = self.mine(self.names())?.remove(0);
                    (s(&p, "source").into(), s(&p, "id").into())
                };
                self.call("open", json!({ "source": src, "id": id, "name": id }))?;
            }
            "auto" => return self.auto(),
            "export" => return self.export(),
            "import" => return self.import(),
            "fluid" => {
                let v = self.call("fluid", json!({}))?;
                if json_out {
                    show(&v)
                } else {
                    let r: Vec<Vec<String>> = list(&v)
                        .iter()
                        .map(|x| {
                            let state = if x["update"] == true {
                                "update ready"
                            } else if x["installed"] == true {
                                "installed"
                            } else if x["can"] == true {
                                "not installed"
                            } else {
                                "not for this computer"
                            };
                            vec![
                                s(&x["app"], "id").into(),
                                s(&x["app"], "version").into(),
                                s(&x["app"], "new_version").into(),
                                state.into(),
                            ]
                        })
                        .collect();
                    say::table(&r, &[20, 12, 12, 30]);
                }
            }
            "tools" => {
                let want = self.names().join(" ").to_lowercase();
                let l: Vec<Value> = list(&self.call("tools", json!({}))?)
                    .into_iter()
                    .filter(|t| want.is_empty() || s(t, "cat").to_lowercase() == want)
                    .collect();
                if json_out {
                    show(&json!(l))
                } else if l.is_empty() {
                    return Err("There is no such category. See them all with: fluidstore tools".into());
                } else {
                    say::table(
                        &l.iter()
                            .map(|t| {
                                vec![
                                    s(t, "name").into(),
                                    s(t, "cmd").into(),
                                    s(t, "cat").into(),
                                    s(t, "summary").into(),
                                ]
                            })
                            .collect::<Vec<_>>(),
                        &[18, 14, 12, 60],
                    );
                }
            }
            "history" => {
                let h = self.call("load", json!({}))?["history"].clone();
                if json_out {
                    show(&h)
                } else {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    let ago = |t: u64| match now.saturating_sub(t) {
                        x if x < 3600 => format!("{} min ago", x / 60),
                        x if x < 172_800 => format!("{} h ago", x / 3600),
                        x => format!("{} days ago", x / 86_400),
                    };
                    say::table(
                        &list(&h)
                            .iter()
                            .take(60)
                            .map(|x| {
                                vec![
                                    s(x, "name").into(),
                                    s(x, "what").into(),
                                    s(x, "source").into(),
                                    ago(x["time"].as_u64().unwrap_or(0)),
                                ]
                            })
                            .collect::<Vec<_>>(),
                        &[40, 10, 12, 20],
                    );
                }
            }
            "log" => println!("{}", self.call("log", json!({}))?.as_str().unwrap_or("")),
            "self-update" => return self.itself(),
            "perms" => {
                let v = self.call("perms", json!({ "id": self.w(1) }))?;
                if json_out {
                    show(&v)
                } else {
                    list(&v).iter().for_each(|p| {
                        println!(
                            "{:<10} {}",
                            s(p, "key"),
                            if p["on"] == true { warn("on") } else { good("off") }
                        )
                    })
                }
            }
            "perm" => {
                if !self.may("Change it?") {
                    return Ok(false);
                }
                self.call("set_perm", json!({ "id": self.w(1), "key": self.w(2), "on": self.w(3) == "on" }))?;
                eprintln!("Done.");
            }
            "remote" => {
                if !self.may("Add it?") {
                    return Ok(false);
                }
                self.call("add_remote", json!({ "name": self.w(1), "url": self.w(2) }))?;
                eprintln!("Done.");
            }
            c => return Err(format!("There is no command called {c}. See: fluidstore help")),
        }
        Ok(true)
    }

    // ---- finding ----

    /// "install apt nginx" also works, with the source as a word of its own.
    fn old_way(&self) -> bool {
        self.a.words.len() >= 3 && self.is_source(self.w(1))
    }
    fn is_source(&self, x: &str) -> bool {
        ["fluid", "link", "web", "kde", "gnome"].contains(&x)
            || fdroid::is(x)
            || fluidstore_core::sources::get(x).is_some()
    }

    /// One app as source, id and remote, from whatever way it was typed.
    fn one(&self, n: &[String]) -> R<(String, String, String)> {
        if self.old_way() {
            return Ok((self.w(1).into(), self.w(2).into(), self.w(3).into()));
        }
        let name = n.first().ok_or("Which app? For example: fluidstore info nginx")?;
        let p = self.look(name)?;
        Ok((s(&p, "source").into(), s(&p, "id").into(), s(&p, "origin").into()))
    }

    /// Finds what someone means by a name. Several places to get it from become a question.
    fn look(&self, name: &str) -> R<Value> {
        if let Some((src, id)) = name.split_once(':') {
            if self.is_source(src) {
                let origin = if src == "flatpak" { "flathub" } else { "" };
                return Ok(json!({ "source": src, "id": id, "name": id, "origin": origin }));
            }
        }
        if name.contains("github.com/") {
            let r = fluidstore_core::github::repo(name).ok_or("That isn't a GitHub project.")?;
            return Ok(json!({ "source": "link", "id": r, "name": r }));
        }
        let v = self.call("search", json!({ "q": name }))?;
        let n = name.to_lowercase();
        let ready: Vec<String> = list(&self.call("sources", json!({}))?)
            .iter()
            .filter(|x| x["ready"] == true)
            .map(|x| s(x, "id").to_string())
            .collect();
        let usable = |p: &Value| {
            !fluidstore_core::sources::get(s(p, "source"))
                .is_some_and(|_| !ready.iter().any(|r| r == s(p, "source")))
        };
        // Only exact names count. Something that merely sounds alike must never be installed by accident.
        let mut l: Vec<Value> = list(&v["results"])
            .iter()
            .flat_map(|r| {
                let same = s(r, "name").to_lowercase() == n;
                list(&r["from"]).into_iter().filter(move |_| true).map(move |p| (same, p)).collect::<Vec<_>>()
            })
            .filter(|(same, p)| *same || plain(s(p, "id")).to_lowercase() == n)
            .map(|x| x.1)
            .filter(usable)
            .collect();
        for t in list(&self.call("tools", json!({}))?)
            .iter()
            .filter(|t| s(t, "name").to_lowercase() == n || s(t, "cmd").to_lowercase() == n)
        {
            for p in list(&t["from"]).into_iter().filter(usable) {
                if !l.iter().any(|x| key(x) == key(&p)) {
                    l.push(p);
                }
            }
        }
        if let Some(o) = &self.a.only {
            l.retain(|p| o.iter().any(|x| x == s(p, "source")));
        }
        // What people expect first on a server: the system's own packages.
        let order = [
            "fluid", "apt", "dnf", "zypper", "pacman", "apk", "winget", "flatpak", "snap", "brew", "scoop",
            "choco",
        ];
        l.sort_by_key(|p| order.iter().position(|o| *o == s(p, "source")).unwrap_or(50));
        match l.len() {
            0 => {
                let near: Vec<String> =
                    list(&v["results"]).iter().take(5).map(|r| s(r, "name").to_string()).collect();
                Err(if near.is_empty() {
                    format!("Nothing is called {name}.")
                } else {
                    format!("Nothing is called exactly {name}. Close: {}.\nSee more with: fluidstore search {name}", near.join(", "))
                })
            }
            1 => Ok(l.remove(0)),
            _ if !say::asks() || self.has("--yes") => {
                eprintln!(
                    "{}",
                    dim(&format!(
                        "{name}: taking {} of {} places. Choose another one with source:name.",
                        key(&l[0]),
                        l.len()
                    ))
                );
                Ok(l.remove(0))
            }
            n => {
                eprintln!("{name} is in {n} places:");
                for (i, p) in l.iter().enumerate() {
                    eprintln!(
                        "  {}  {} {}  {}",
                        bold(&(i + 1).to_string()),
                        say::fit(s(p, "source"), 9),
                        say::fit(s(p, "id"), 34),
                        dim(s(p, "version"))
                    );
                }
                let i = say::choose("Which one?", n).ok_or("Stopped. Nothing changed.")?;
                Ok(l.remove(i))
            }
        }
    }

    /// Installed apps by name. Every name has to match something.
    fn mine(&self, names: &[String]) -> R<Vec<Value>> {
        if names.is_empty() {
            return Err("Which app? See them with: fluidstore list".into());
        }
        let mut all = list(&self.call("installed", json!({}))?["packages"]);
        all.extend(
            list(&self.call("fluid", json!({ "check": false }))?)
                .into_iter()
                .filter(|x| x["installed"] == true)
                .map(|x| x["app"].clone()),
        );
        names
            .iter()
            .map(|n| {
                let mut l: Vec<&Value> = all.iter().filter(|p| answers(p, n)).collect();
                match l.len() {
                    0 => Err(format!("{n} isn't installed.")),
                    1 => Ok(l.remove(0).clone()),
                    k if say::asks() && !self.has("--yes") => {
                        eprintln!("{n} is installed {k} times:");
                        l.iter().enumerate().for_each(|(i, p)| {
                            eprintln!(
                                "  {}  {} {}",
                                bold(&(i + 1).to_string()),
                                say::fit(&key(p), 44),
                                dim(s(p, "version"))
                            )
                        });
                        say::choose("Which one?", k)
                            .map(|i| l[i].clone())
                            .ok_or_else(|| "Stopped. Nothing changed.".into())
                    }
                    _ => Err(format!(
                        "{n} is installed more than once: {}. Say which one.",
                        l.iter().map(|p| key(p)).collect::<Vec<_>>().join(", ")
                    )),
                }
            })
            .collect()
    }

    fn updates(&self) -> R<Value> {
        let mut v = self.call("updates", json!({}))?;
        if self.a.only.as_ref().is_none_or(|o| o.iter().any(|x| x == "fluid")) {
            for x in list(&self.call("fluid", json!({}))?).into_iter().filter(|x| x["update"] == true) {
                v["packages"].as_array_mut().ok_or("no answer")?.push(x["app"].clone());
            }
        }
        Ok(v)
    }

    // ---- showing ----

    fn trouble(&self, v: &Value) {
        list(&v["problems"])
            .iter()
            .for_each(|p| eprintln!("{} {} didn't answer: {}", warn("!"), s(p, "name"), s(p, "why")));
    }

    fn found(&self, v: &Value) {
        let l = list(&v["results"]);
        let r: Vec<Vec<String>> = l
            .iter()
            .take(if self.has("--all") { 600 } else { 25 })
            .map(|r| {
                let from: Vec<String> = list(&r["from"]).iter().map(key).collect();
                vec![s(r, "name").into(), from.join(" "), s(r, "summary").into()]
            })
            .collect();
        say::table(&r, &[28, 52, 70]);
        if l.len() > r.len() {
            println!("{}", dim(&format!("{} more. Add --all to see them", l.len() - r.len())));
        } else if l.is_empty() {
            println!("Nothing found.");
        }
        self.trouble(v);
    }

    fn installed(&self, v: &Value) {
        let all = list(&v["packages"]);
        // Servers hold thousands of parts. What someone asked for themselves is the interesting bit.
        let by_hand: Vec<String> = list(&self.call("by_hand", json!({})).unwrap_or_default())
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        let shown: Vec<&Value> = all
            .iter()
            .filter(|p| {
                self.has("--all")
                    || !["package", "firmware"].contains(&s(p, "type"))
                    || by_hand.iter().any(|b| b == plain(s(p, "id")))
            })
            .collect();
        say::table(
            &shown
                .iter()
                .map(|p| {
                    vec![
                        s(p, "name").into(),
                        key(p),
                        s(p, "version").into(),
                        if p["held"] == true { "held".into() } else { String::new() },
                    ]
                })
                .collect::<Vec<_>>(),
            &[30, 46, 28, 6],
        );
        println!(
            "{}",
            dim(&if shown.len() == all.len() {
                format!("{} in all", all.len())
            } else {
                format!(
                    "{} shown, {} system parts hidden. Add --all to see them",
                    shown.len(),
                    all.len() - shown.len()
                )
            })
        );
        self.trouble(v);
    }

    fn offered(&self, v: &Value) {
        let l = list(&v["packages"]);
        say::table(
            &l.iter()
                .map(|p| {
                    vec![
                        s(p, "name").into(),
                        s(p, "source").into(),
                        s(p, "version").into(),
                        format!("-> {}", s(p, "new_version")),
                    ]
                })
                .collect::<Vec<_>>(),
            &[36, 10, 30, 34],
        );
        println!(
            "{}",
            if l.is_empty() {
                good("Everything is current")
            } else {
                format!("{} to update. Get them with: fluidstore update", bold(&l.len().to_string()))
            }
        );
        self.trouble(v);
    }

    fn details(&self, src: &str, id: &str, v: &Value) {
        println!("{}  {}", bold(id), dim(src));
        for (k, n) in [
            ("version", "Version"),
            ("dev", "Maker"),
            ("license", "License"),
            ("size", "Size"),
            ("home", "Website"),
            ("code", "Source code"),
        ] {
            if !s(v, k).is_empty() {
                println!("{n:<12} {}", s(v, k));
            }
        }
        if !s(v, "text").is_empty() {
            println!("\n{}", s(v, "text"));
        }
    }

    // ---- changing ----

    /// Shows what would happen, asks once, then does it all.
    fn apply(&self, todo: Vec<Value>, question: &str) -> R<bool> {
        if todo.is_empty() {
            println!("Nothing to do.");
            return Ok(true);
        }
        let mut admin = false;
        for t in &todo {
            if let Ok(p) = self.call("plan", t.clone()) {
                admin |= p["admin"] == true;
                let args: Vec<String> = list(&p["args"])
                    .iter()
                    .filter_map(|a| {
                        a.as_str().map(|a| {
                            if a.contains('\n') {
                                "(several updates)".into()
                            } else {
                                a.to_string()
                            }
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    dim(&format!(
                        "  {}{} {}",
                        if p["admin"] == true && cfg!(target_os = "linux") && !run::is_root() {
                            "sudo "
                        } else {
                            ""
                        },
                        s(&p, "program"),
                        args.join(" ")
                    ))
                );
            } else {
                println!(
                    "{}",
                    dim(&format!(
                        "  {} {} from {}",
                        s(t, "action"),
                        s(t, "name"),
                        if s(t, "source") == "fluid" { "its signed release" } else { s(t, "source") }
                    ))
                );
            }
        }
        if !question.is_empty() && !self.may(question) {
            return Ok(false);
        }
        // Ask for the password now, in peace, and not in the middle of a progress line.
        if admin {
            run::unlock()?;
        }
        let (mut fine, n) = (true, todo.len());
        for (i, t) in todo.iter().enumerate() {
            let mut bar = say::Bar::new(s(t, "name"), self.has("--verbose"));
            let mut a = t.clone();
            a["job"] = json!(format!("cli-{i}"));
            match self.app.job(&a, &mut |p| bar.tell(p)) {
                Ok(v) => bar.end(Ok(s(&v, "version"))),
                Err(e) => {
                    fine = false;
                    bar.end(Err(&e.to_string()));
                }
            }
        }
        if !fine {
            eprintln!("{}", dim("Details: fluidstore log"));
        } else if n > 1 {
            eprintln!("{}", good("All done"));
        }
        Ok(fine)
    }

    fn install(&self) -> R<bool> {
        let l = if self.old_way() {
            vec![json!({ "source": self.w(1), "id": self.w(2), "name": self.w(2), "origin": self.w(3) })]
        } else if self.names().is_empty() {
            return Err("Install what? For example: fluidstore install nginx".into());
        } else {
            self.names().iter().map(|n| self.look(n)).collect::<R<Vec<_>>>()?
        };
        let todo = l.iter().map(|p| json!({ "source": p["source"], "action": "install", "id": p["id"], "origin": p["origin"], "name": p["name"] })).collect();
        self.apply(todo, "Install it?")
    }

    fn remove(&self) -> R<bool> {
        let l = if self.old_way() {
            vec![json!({ "source": self.w(1), "id": self.w(2), "name": self.w(2) })]
        } else {
            self.mine(self.names())?
        };
        let purge = self.has("--purge");
        let todo = l.iter().map(|p| json!({ "source": p["source"], "action": "remove", "id": p["id"], "name": p["name"], "purge": purge })).collect();
        self.apply(todo, if purge { "Remove it with its settings and data?" } else { "Remove it?" })
    }

    fn update(&self) -> R<bool> {
        if self.old_way() {
            return self.apply(
                vec![json!({ "source": self.w(1), "action": "update", "id": self.w(2), "name": self.w(2) })],
                "Update it?",
            );
        }
        if run::is_root() && self.names().is_empty() {
            // Nothing else may keep the lists fresh on a server, and root needs no password for it.
            let fresh = |x: &Value| {
                x["ready"] == true && x["admin"] == true && list(&x["can"]).iter().any(|c| c == "refresh")
            };
            for x in list(&self.call("sources", json!({}))?).iter().filter(|x| fresh(x)) {
                let mut bar = say::Bar::new(&format!("{}'s list", s(x, "name")), self.has("--verbose"));
                let a = json!({ "job": "refresh", "source": x["id"], "action": "refresh" });
                match self.app.job(&a, &mut |p| bar.tell(p)) {
                    Ok(_) => bar.end(Ok("")),
                    Err(e) => bar.end(Err(&e.to_string())),
                }
            }
        }
        let v = self.updates()?;
        let mut l = list(&v["packages"]);
        for n in self.names() {
            if !l.iter().any(|p| answers(p, n)) {
                let _ = self.mine(std::slice::from_ref(n))?;
                eprintln!("{n} is current already.");
            }
        }
        if !self.names().is_empty() {
            l.retain(|p| self.names().iter().any(|n| answers(p, n)));
        } else if !l.is_empty() {
            self.offered(&v);
        }
        let todo = plan(&l, self.names().is_empty());
        if todo.is_empty() {
            println!("{}", good("Everything is current"));
            self.trouble(&v);
            return Ok(true);
        }
        self.apply(todo, "Update?")
    }

    // ---- by itself, and moving house ----

    fn auto(&self) -> R<bool> {
        let set = self.call("load", json!({}))?["settings"].clone();
        let mut new = if set.is_object() { set } else { json!({}) };
        let on = match self.w(1) {
            "" | "status" => {
                let c = auto::choice(&new);
                println!(
                    "{}",
                    if new["bg"] == true && c.every > 0 {
                        format!(
                            "{} Looks every {} hours{}",
                            good("On."),
                            c.every,
                            if c.install { " and installs what it can" } else { " and only tells" }
                        )
                    } else {
                        "Off. Turn it on with: fluidstore auto on".into()
                    }
                );
                return Ok(true);
            }
            "on" => true,
            "off" => false,
            x => return Err(format!("auto takes on or off, not {x}.")),
        };
        let every = match &self.a.every {
            Some(t) => hours(t)?,
            None => new["every"].as_u64().filter(|n| *n > 0).unwrap_or(24),
        };
        if on && !run::is_root() {
            println!("This covers your own apps. To update system packages by themselves too, run: sudo fluidstore auto on");
        }
        self.call("schedule", json!({ "on": on, "every": every }))?;
        new["bg"] = json!(on);
        new["every"] = json!(every);
        if on {
            new["auto"] = json!("install");
        }
        self.call("save", json!({ "key": "settings", "value": new }))?;
        println!(
            "{}",
            if on {
                format!("{} FluidStore updates by itself every {every} hours. See what it did with: fluidstore history", good("On."))
            } else {
                "Off.".into()
            }
        );
        Ok(true)
    }

    fn export(&self) -> R<bool> {
        let v = self.call("installed", json!({}))?;
        let hand: Vec<Value> = list(&self.call("by_hand", json!({}))?);
        let exact = self.has("--exact");
        let mut l: Vec<Value> = list(&v["packages"])
            .into_iter()
            .filter(|p| {
                s(p, "type") != "firmware"
                    && (s(p, "type") != "package"
                        || self.has("--all")
                        || hand.iter().any(|b| b == plain(s(p, "id"))))
            })
            .collect();
        l.extend(
            list(&self.call("fluid", json!({ "check": false }))?)
                .into_iter()
                .filter(|x| x["installed"] == true)
                .map(|x| x["app"].clone()),
        );
        let ids: Vec<&str> = l.iter().filter(|p| s(p, "source") == "flatpak").map(|p| s(p, "id")).collect();
        let builds = if exact { self.call("snapshot", json!({ "ids": ids }))? } else { json!({}) };
        let mut loose = 0;
        let apps: Vec<Value> = l
            .iter()
            .map(|p| {
                let mut a =
                    json!({ "source": p["source"], "id": p["id"], "name": p["name"], "type": p["type"] });
                if !s(p, "origin").is_empty() && s(p, "source") == "flatpak" {
                    a["origin"] = p["origin"].clone();
                }
                let keeps = ["fluid", "link"].contains(&s(p, "source"))
                    || fluidstore_core::sources::get(s(p, "source")).is_some_and(|x| x.exact());
                let build = builds[s(p, "id")].clone();
                if exact
                    && keeps
                    && !s(p, "version").is_empty()
                    && (s(p, "source") != "flatpak" || build.is_string())
                {
                    a["exact"] = json!(true);
                    a["version"] = p["version"].clone();
                    a["build"] = json!(build.as_str().unwrap_or(""));
                } else if exact {
                    loose += 1;
                }
                a
            })
            .collect();
        let host = std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim().to_string();
        let out = json!({ "name": if host.is_empty() { "My computer".into() } else { host }, "by": "", "keep": !exact, "apps": apps });
        let text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
        match self.w(1) {
            "" | "-" => println!("{text}"),
            f => {
                std::fs::write(f, text + "\n").map_err(|e| format!("{f} couldn't be written: {e}"))?;
                eprintln!(
                    "{} {} apps in {f}. On the other computer: fluidstore import {f}",
                    good("✓"),
                    apps.len()
                );
            }
        }
        if loose > 0 {
            eprintln!("{} {loose} can only come as the newest version, because their source doesn't keep older ones.", warn("!"));
        }
        Ok(true)
    }

    fn import(&self) -> R<bool> {
        let v = match self.w(1) {
            "" => return Err("Import what? For example: fluidstore import server.json".into()),
            u if u.starts_with("https://") => self.call("catalog", json!({ "url": u }))?,
            f => self.call("read_catalog", json!({ "text": std::fs::read_to_string(f).map_err(|e| format!("{f} couldn't be read: {e}"))? }))?,
        };
        let have: Vec<String> = list(&self.call("installed", json!({}))?["packages"])
            .iter()
            .map(|p| format!("{}:{}", s(p, "source"), plain(s(p, "id"))))
            .collect();
        let ready: Vec<Value> = list(&self.call("sources", json!({}))?);
        let can = |x: &str| !ready.iter().any(|r| s(r, "id") == x && r["ready"] != true);
        let all = list(&v["apps"]);
        let (new, here): (Vec<Value>, Vec<Value>) = all
            .into_iter()
            .partition(|p| !have.contains(&format!("{}:{}", s(p, "source"), plain(s(p, "id")))));
        let (new, no): (Vec<Value>, Vec<Value>) = new.into_iter().partition(|p| can(s(p, "source")));
        println!(
            "{}: {} to install, {} already here{}",
            bold(s(&v, "name")),
            new.len(),
            here.len(),
            if no.is_empty() {
                String::new()
            } else {
                format!(", {} from sources this computer doesn't have", no.len())
            }
        );
        let todo = new.iter().map(|p| json!({ "source": p["source"], "action": "install", "id": p["id"], "origin": p["origin"], "name": p["name"], "exact": p["exact"], "version": p["version"], "build": p["build"] })).collect();
        self.apply(todo, "Install them?")
    }

    /// Replaces this program with the newest one, after checking its signature.
    fn itself(&self) -> R<bool> {
        let now = env!("CARGO_PKG_VERSION");
        let new = self.call("self_newest", json!({}))?;
        let v = s(&new, "version");
        if !fluidstore_core::version::newer(v, now) {
            println!("You have the newest version, {now}.");
            return Ok(true);
        }
        if s(&new, "file").is_empty() {
            return Err("The newest release has no command line version for this computer.".into());
        }
        let exe = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| e.to_string())?;
        if std::env::var_os("APPIMAGE").is_some() || exe.starts_with("/usr/bin") || exe.starts_with("/nix") {
            return Err(format!(
                "Version {v} is out. This copy came with a package or the app, so update that."
            ));
        }
        if !self.may(&format!("Update FluidStore from {now} to {v}?")) {
            return Ok(false);
        }
        let mut bar = say::Bar::new("FluidStore", self.has("--verbose"));
        let r = self.app.job(&json!({ "job": "self", "source": "self", "action": "update", "id": "fluidstore", "name": "FluidStore", "to": exe }), &mut |p| bar.tell(p));
        match r {
            Ok(_) => bar.end(Ok(v)),
            Err(e) => return Err(e.to_string()),
        }
        Ok(true)
    }
}

/// Turns a list of updates into as few steps as possible: one for each source that is updated whole.
fn plan(l: &[Value], whole: bool) -> Vec<Value> {
    let mut by: Vec<(String, Vec<&Value>)> = vec![];
    for p in l {
        match by.iter_mut().find(|b| b.0 == s(p, "source")) {
            Some(b) => b.1.push(p),
            None => by.push((s(p, "source").into(), vec![p])),
        }
    }
    let admin = |x: &str| fluidstore_core::sources::get(x).is_some_and(|x| x.admin());
    let own = |x: &str| fluidstore_core::sources::get(x).is_none();
    let mut out = vec![];
    if whole {
        let a: Vec<&str> = by.iter().map(|b| b.0.as_str()).filter(|x| admin(x)).collect();
        match a.len() {
            0 => {}
            1 => out.push(json!({ "source": a[0], "action": "update-all", "name": a[0] })),
            _ => out.push(
                json!({ "source": "system", "action": "update-all", "with": a, "name": a.join(" and ") }),
            ),
        }
    }
    for (src, l) in &by {
        if whole && admin(src) {
            continue;
        }
        if whole && !own(src) && l.len() > 1 && src != "fwupd" {
            out.push(json!({ "source": src, "action": "update-all", "name": src }));
        } else if admin(src) && l.len() > 1 {
            let ids: Vec<&str> = l.iter().map(|p| s(p, "id")).collect();
            out.push(json!({ "source": src, "action": "update", "id": ids[0], "ids": ids, "name": format!("{} from {src}", ids.len()) }));
        } else {
            out.extend(
                l.iter()
                    .map(|p| json!({ "source": src, "action": "update", "id": p["id"], "name": p["name"] })),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_people_type() {
        let a = read(["install", "nginx", "-y", "--only", "apt,snap"].map(String::from).to_vec()).unwrap();
        assert_eq!((a.words.len(), a.flags[0].as_str(), a.only.unwrap().len()), (2, "--yes", 2));
        assert!(read(vec!["--nope".into()]).is_err() && read(vec!["--only".into()]).is_err());
        assert_eq!((hours("6h"), hours("2d"), hours("12")), (Ok(6), Ok(48), Ok(12)));
        assert!(
            hours("0h").is_err()
                && hours("soon").is_err()
                && hours("99w").is_err()
                && hours("99999999999999999999d").is_err()
        );
        let p = json!({ "source": "apt", "id": "nginx:amd64", "name": "nginx" });
        assert!(
            answers(&p, "nginx")
                && answers(&p, "apt:nginx")
                && answers(&p, "Nginx")
                && !answers(&p, "snap:nginx")
                && !answers(&p, "ngin")
        );
    }

    #[test]
    fn updates_ask_for_the_password_once() {
        let p = |src: &str, id: &str| json!({ "source": src, "id": id, "name": id });
        let l =
            [p("apt", "a"), p("apt", "b"), p("snap", "c"), p("npm", "d"), p("npm", "e"), p("link", "x/y")];
        let all = plan(&l, true);
        let names: Vec<&str> = all.iter().map(|x| s(x, "source")).collect();
        assert_eq!(names, ["system", "npm", "link"]);
        let some = plan(&l[..3], false);
        assert_eq!((some.len(), some[0]["ids"].as_array().unwrap().len()), (2, 2));
    }
}
