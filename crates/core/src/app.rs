//! The one door into the engine: `App::call` takes a JSON command and returns JSON.
//! `App::job` makes a change, tells how far it is, and writes it into the history.
use crate::desktop::Menu;
use crate::run::{Progress, Runner, System};
use crate::source::{Action, Can, Error, Package, Plan, Query, Source};
use crate::store::Store;
use crate::{
    addons, android, assets, auto, catalog, desktop, fdroid, flatpak, fluid, github, hub, info, log, merge,
    phone, reach, run, sources, tools, version, web,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a phone does once the file is there.
const ASKS: &str = "Installing. Android may ask you to confirm";

pub struct App {
    runner: Box<dyn Runner>,
    dirs: Vec<PathBuf>,
    store: Store,
    /// One change at a time per tool: two copies of a package manager would block each other.
    busy: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    stops: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// FluidStore is about to restart, so nothing new starts.
    leaving: AtomicBool,
    /// Where big lists are kept, and the Android catalog once it has been read.
    cache: Option<PathBuf>,
    apks: Mutex<Option<Arc<Vec<fdroid::Apk>>>>,
    /// What Android listed last. Reading it again takes a second or two.
    seen: Mutex<Vec<phone::Installed>>,
    /// Set when FluidStore runs on Android itself.
    phone: Option<Box<dyn phone::Phone>>,
    /// Nobody is there to type a password, so never ask for one.
    alone: AtomicBool,
}

/// The person's GitHub token, in a file only they can read. It is never exported, logged or shown.
const TOKEN: &str = "github-token";
const WAIT: Duration = Duration::from_secs(90);
/// How many sources are asked at once.
const AT_ONCE: usize = 8;
/// More search results than this help nobody.
const MOST: usize = 600;

impl App {
    /// The real one. `file` is where it remembers things.
    pub fn new(file: Option<PathBuf>) -> Self {
        Self::with(Box::<System>::default(), if cfg!(windows) { vec![] } else { desktop::data_dirs() }, file)
    }

    /// For the command line: passwords are asked for in the terminal.
    pub fn in_terminal(file: Option<PathBuf>) -> Self {
        Self::with(
            Box::new(System::in_terminal()),
            if cfg!(windows) { vec![] } else { desktop::data_dirs() },
            file,
        )
    }

    pub fn with(runner: Box<dyn Runner>, dirs: Vec<PathBuf>, file: Option<PathBuf>) -> Self {
        if let Some(f) = &file {
            log::open(f.with_file_name("log.txt"));
            log::note(&format!(
                "FluidStore {} on {} {}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH
            ));
        }
        let cache = file.as_ref().and_then(|f| f.parent()).map(|d| d.join("cache"));
        if let Some(t) = file.as_ref().and_then(|f| std::fs::read_to_string(f.with_file_name(TOKEN)).ok()) {
            runner.github(t.trim());
        } else if let Ok(t) = std::env::var("FLUIDSTORE_GITHUB_TOKEN") {
            // CI machines share their address, so GitHub's limit for strangers is often used up there.
            runner.github(t.trim());
        }
        if let Some(c) = &cache {
            runner.keep_in(c.join("answers"));
        }
        let store = Store::open(file);
        let own = store.get("own");
        if own.as_array().is_some_and(|l| !l.is_empty()) {
            fluid::learn(&own);
        }
        App {
            runner,
            dirs,
            store,
            cache,
            apks: Default::default(),
            seen: Default::default(),
            busy: Default::default(),
            stops: Default::default(),
            leaving: Default::default(),
            alone: Default::default(),
            phone: None,
        }
    }

    /// The same engine on a phone, where Android installs and lists the apps.
    pub fn on(mut self, p: Box<dyn phone::Phone>) -> Self {
        fdroid::on_phone(p.sdk());
        self.phone = Some(p);
        self
    }

    pub fn call(&self, cmd: &str, a: &Value) -> Result<Value, Error> {
        match cmd {
            "about" => Ok(
                json!({ "version": env!("CARGO_PKG_VERSION"), "os": std::env::consts::OS, "arch": std::env::consts::ARCH, "browser": self.browser(), "browsers": self.phone.as_ref().and_then(|p| p.sites().ok()).map_or(vec![], |s| s.browsers), "desktop": addons::desktop(&*self.runner), "background": auto::possible(&*self.runner), "restart": cfg!(target_os = "linux") && std::path::Path::new("/run/reboot-required").exists() }),
            ),
            "sources" => Ok(self.sources()),
            "installed" => Ok(self.installed(a)),
            "updates" => Ok(self.updates(a)),
            "search" => Ok(self.search(a)),
            "browse" if self.phone.is_some() => Ok(json!(phone::browse(
                &self.apks(),
                text(a, "list"),
                a["page"].as_u64().unwrap_or(1) as usize
            )?)),
            "pick" if self.phone.is_some() => {
                Ok(phone::pick(&self.apks(), text(a, "day")).map_or(Value::Null, |a| {
                    let mut v = fdroid::details(a);
                    v["type"] = json!(fdroid::package(a).what);
                    v
                }))
            }
            "browse" => Ok(json!(catalog::browse(
                &*self.runner,
                text(a, "list"),
                a["page"].as_u64().unwrap_or(1) as u32
            )?)),
            "pick" => catalog::pick(&*self.runner, text(a, "day")),
            "details" => self.details(a),
            "fluid" => Ok(self.fluid(a["check"].as_bool().unwrap_or(true))),
            "web" => Ok(json!(web::sites()
                .iter()
                .filter(|s| !(s.desk && self.phone.is_some()))
                .map(|s| {
                    let mut v = json!(web::package(s));
                    v["cat"] = json!(s.cat);
                    v
                })
                .collect::<Vec<_>>())),
            "android" => {
                let mut v = if self.phone.is_some() {
                    json!({ "possible": true, "ready": true, "phone": true, "play": true })
                } else {
                    android::state(&*self.runner)
                };
                if text(a, "q").is_empty() && text(a, "src").is_empty() && text(a, "group").is_empty() {
                    (v["apps"], v["groups"]) = self.front();
                } else {
                    let l = self.apks();
                    v["apps"] = json!(l.len());
                    v["groups"] = match text(a, "q") {
                        "" if !text(a, "src").is_empty() => fdroid::of(&l, text(a, "src"), text(a, "group")),
                        "" => fdroid::browse(&l, text(a, "group"), 6),
                        q => json!([{ "group": "Found", "apps": merge::merge(fdroid::search(&l, q)) }]),
                    };
                }
                v["repos"] = json!(self.repos());
                Ok(v)
            }
            // Reads the big list ahead of time, so nothing has to wait for it later.
            "warm" => Ok(json!(self.apks().len())),
            "reach" => self.reach(a, true),
            "reach_all" => Ok(self.reach_all(a)),
            "app_page" => {
                self.phone()?.page(&self.package_name(text(a, "source"), text(a, "id"))?).map(|_| Value::Null)
            }
            "repo_add" => {
                let new = fdroid::meet(&*self.runner, text(a, "url"))?;
                self.repo(&json!({ "id": new.id, "name": new.name, "url": new.url, "about": new.about, "on": true }), false)?;
                Ok(json!(new))
            }
            "repo_set" => {
                self.repo(&json!({ "id": text(a, "id"), "on": a["on"] }), false).map(|_| Value::Null)
            }
            "repo_remove" => self.repo(&json!({ "id": text(a, "id") }), true).map(|_| Value::Null),
            "may_install" => Ok(json!(self.phone.as_ref().is_none_or(|p| p.allowed()))),
            "allow_install" => self.phone()?.allow().map(|v| json!(v)),
            "picture" => self.picture(text(a, "url")).map(|v| json!(v)),
            "play_open" if self.phone.is_some() => {
                let url = match (text(a, "id"), text(a, "q")) {
                    ("", q) => format!("market://search?c=apps&q={}", encoded(q)),
                    (id, _) => format!("market://details?id={}", crate::source::check_id(id)?),
                };
                self.phone()?.view(&url).map(|_| Value::Null)
            }
            "play_open" => {
                android::play_open(&*self.runner, text(a, "id"), text(a, "q")).map(|_| Value::Null)
            }
            "tools" => Ok(tools::list(&self.ready().map(|s| s.id()).collect::<Vec<_>>())),
            "addons" => Ok(addons::state(&*self.runner)),
            "addons_list" => Ok(json!(addons::browse(
                &*self.runner,
                text(a, "group"),
                text(a, "sort"),
                text(a, "q"),
                a["page"].as_u64().unwrap_or(1) as u32
            )?)),
            "use" => addons::apply(&*self.runner, text(a, "source"), text(a, "id"), &self.store.get("links"))
                .map(|m| json!(m)),
            "github" => self.github(a),
            "publish" => crate::publish::call(&*self.runner, self.store.dir(), a),
            "schedule" => auto::schedule(
                &*self.runner,
                a["on"].as_bool().unwrap_or(false),
                a["every"].as_u64().unwrap_or(24),
            )
            .map(|_| Value::Null),
            "snapshot" => Ok(self.snapshot(a)),
            "by_hand" => Ok(json!(self.by_hand())),
            "self_newest" => {
                let r = github::latest(&*self.runner, fluid::SELF.repo)?;
                let f = cli_file().filter(|n| r.files.iter().any(|f| f.name == *n));
                Ok(json!({ "version": r.version, "file": f.unwrap_or("") }))
            }
            "android_close" => android::close(&*self.runner).map(|_| Value::Null),
            "link" => self.link(text(a, "url")),
            "github_apps" => self.on_github(a),
            "plan" => Ok(json!(self.plan(a)?)),
            "open" => self.open(a),
            "perms" => Ok(flatpak::read(&self.runner.read(&flatpak::show(text(a, "id"))?, WAIT)?)),
            "set_perm" => {
                self.quick(&flatpak::set(text(a, "id"), text(a, "key"), a["on"].as_bool().unwrap_or(false))?)
            }
            "reset_perms" => self.quick(&flatpak::reset(text(a, "id"))?),
            "remotes" => Ok(flatpak::read_remotes(&self.runner.read(&flatpak::remotes(), WAIT)?)),
            "add_remote" => {
                self.quick(&flatpak::add_remote(text(a, "name"), text(a, "url"))?)?;
                // Without its list nobody would ever see its apps. If this fails, the next refresh gets it.
                let _ = self.quick(&flatpak::fetch_list(text(a, "name"))?);
                Ok(Value::Null)
            }
            "feed" => Ok(self.feed(a)),
            // The browser installs a web app: this opens the site there, and the person presses the rest.
            "web_visit" => {
                self.phone()?.visit(&web::check(text(a, "id"))?, text(a, "browser")).map(|_| Value::Null)
            }
            // Most browsers only put an icon on the home screen and tell nobody. Then the person says it is there.
            "web_added" => {
                let (id, b) = (web::check(text(a, "id"))?, text(a, "browser"));
                let name = web::clean_name(text(a, "name"), &id);
                if self.phone().is_ok() && !self.sites()?.apps.iter().any(|x| x.url == id) {
                    self.store
                        .change("links", |l| {
                            if let Some(l) = l.as_array_mut() {
                                l.retain(|x| x["web"] != id.as_str());
                                l.push(
                                json!({ "web": id, "name": name, "pinned": false, "kept": true, "full": b }),
                            );
                            }
                        })
                        .map_err(Error::Failed)?;
                }
                Ok(Value::Null)
            }
            "browsers" => {
                let known = self.runner.has("flatpak") && {
                    let o = self.runner.read(&flatpak::remotes(), WAIT).unwrap_or_default();
                    flatpak::read_remotes(&o)
                        .as_array()
                        .is_some_and(|l| l.iter().any(|r| r["name"] == "flathub"))
                };
                Ok(json!(web::offers(&*self.runner, known)))
            }
            "remote_apps" => {
                let mut l = self.remote_apps(text(a, "name"))?;
                l.sort_by_key(|p| p.name.to_lowercase());
                Ok(json!(l))
            }
            "remove_remote" => {
                self.quick(&flatpak::remove_remote(text(a, "name"), a["user"].as_bool().unwrap_or(false))?)
            }
            "hold" if own_source(text(a, "source")) => {
                self.stay(
                    &format!("{}:{}", text(a, "source"), text(a, "id")),
                    a["on"].as_bool().unwrap_or(true),
                );
                Ok(Value::Null)
            }
            "hold" => self.quick(
                &source(text(a, "source"))?
                    .act(&Action::Hold { id: text(a, "id").into(), on: a["on"].as_bool().unwrap_or(true) })?,
            ),
            "catalog" => self.catalog(text(a, "url")),
            "log" => {
                let on: Vec<&str> = self.ready().map(|s| s.id()).collect();
                Ok(json!(format!(
                    "FluidStore {} on {} {}, {} {}\nSources: {}\n\n{}",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
                    std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
                    on.join(", "),
                    log::text()
                )))
            }
            "log_add" => {
                log::note(&format!("window: {}", text(a, "text").chars().take(1500).collect::<String>()));
                Ok(Value::Null)
            }
            "log_clear" => {
                log::clear();
                Ok(Value::Null)
            }
            "read_catalog" => read_catalog(text(a, "text")),
            "stop" => {
                if let Some(s) = self.stops.lock().unwrap().get(text(a, "job")) {
                    s.store(true, Ordering::Relaxed);
                }
                Ok(Value::Null)
            }
            "load" => Ok(self.store.all()),
            "save" => self
                .store
                .change(text(a, "key"), |v| *v = a["value"].clone())
                .map(|_| Value::Null)
                .map_err(Error::Failed),
            _ => Err(Error::Failed(format!("There is no command called {cmd}."))),
        }
    }

    // ---- asking ----

    fn ready(&self) -> impl Iterator<Item = &'static dyn Source> + '_ {
        sources::all().filter(|s| self.runner.has(s.program()))
    }

    fn sources(&self) -> Value {
        json!(sources::all().map(|s| json!({ "id": s.id(), "name": s.name(), "kind": s.kind(), "program": s.program(), "ready": self.runner.has(s.program()), "can": s.can(), "admin": s.admin(), "exact": s.exact() })).collect::<Vec<_>>())
    }

    /// Asks every source that can answer, a few at a time. One that fails never hides the others.
    fn ask(&self, q: &Query, a: &Value, skip: &[&str]) -> (Vec<Package>, Vec<Value>) {
        let need = match q {
            Query::Installed => Can::List,
            Query::Updates => Can::Updates,
            Query::Search(_) => Can::Search,
            Query::Info(_) => Can::Info,
            Query::Held => Can::Hold,
        };
        let only: Option<Vec<&str>> =
            a["only"].as_array().map(|l| l.iter().filter_map(Value::as_str).collect());
        let list: Vec<_> = self
            .ready()
            .filter(|s| {
                s.can().contains(&need)
                    && !skip.contains(&s.id())
                    && only.as_ref().is_none_or(|o| o.contains(&s.id()))
            })
            .collect();
        let (mut packages, mut problems) = (vec![], vec![]);
        for group in list.chunks(AT_ONCE) {
            let done: Vec<_> = std::thread::scope(|t| {
                let h: Vec<_> = group.iter().map(|s| t.spawn(move || self.read(*s, q))).collect();
                h.into_iter()
                    .map(|h| {
                        h.join().unwrap_or_else(|_| {
                            Err(Error::Failed("This source stopped unexpectedly.".into()))
                        })
                    })
                    .collect()
            });
            for (s, r) in group.iter().zip(done) {
                match r {
                    Ok(l) => packages.extend(l),
                    Err(e) => {
                        problems.push(json!({ "source": s.id(), "name": s.name(), "why": e.to_string() }))
                    }
                }
            }
        }
        (packages, problems)
    }

    fn read(&self, s: &dyn Source, q: &Query) -> Result<Vec<Package>, Error> {
        let get =
            |q: &Query| s.query(q).and_then(|p| self.runner.read(&p, WAIT)).and_then(|o| s.parse(q, &o));
        let mut l = get(q)?;
        // Some tools list updates without the version you have now, so look that up.
        if *q == Query::Updates && l.iter().any(|p| p.version.is_empty()) {
            let have: HashMap<String, Package> =
                get(&Query::Installed).unwrap_or_default().into_iter().map(|p| (p.id.clone(), p)).collect();
            for p in l.iter_mut().filter(|p| p.version.is_empty()) {
                p.version = have.get(&p.id).map(|h| h.version.clone()).unwrap_or_default();
            }
        }
        Ok(l)
    }

    fn describe(&self, l: &mut [Package]) {
        let menu = !self.dirs.is_empty();
        if menu {
            Menu::read(&self.dirs).describe(l, &*self.runner);
        }
        for p in l {
            if p.what.is_empty() && tools::is(&p.source, &p.id) {
                p.what = "cli".into();
            }
            if p.what.is_empty() {
                // A snap that isn't in the menu is a theme, a runtime or a codec.
                p.what = if menu && p.source == "snap" { "package" } else { what(&p.source) }.into();
            }
            // Windows opens apps by their Start menu name.
            p.opens |= cfg!(windows) && ["winget", "choco", "scoop"].contains(&p.source.as_str());
        }
    }

    fn installed(&self, a: &Value) -> Value {
        let ((mut l, mut problems), (held, _)) = std::thread::scope(|t| {
            let h = t.spawn(|| self.ask(&Query::Held, a, &[]));
            (self.ask(&Query::Installed, a, &[]), h.join().unwrap_or_default())
        });
        for h in held {
            if let Some(p) = l
                .iter_mut()
                .find(|p| p.source == h.source && p.id.split(':').next() == h.id.split(':').next())
            {
                p.held = true;
            }
        }
        self.describe(&mut l);
        if self.phone.is_none() {
            l.extend(self.links_here().into_iter().map(|x| x.0));
        }
        l.extend(match &self.phone {
            Some(_) => self.sites().map_or(vec![], |s| phone::web(&s, &self.store.get("links"))),
            None => web::here(&Menu::read(&self.dirs), &self.store.get("links")),
        });
        l.extend(self.androids());
        l.extend(addons::here(&self.store.get("links")));
        if let Some(p) = &self.phone {
            match self.list(p.as_ref()) {
                Ok(x) => l.extend(phone::here(&x, &self.apks(), &self.store.get("links"))),
                Err(e) => {
                    problems.push(json!({ "source": "android", "name": "Android", "why": e.to_string() }))
                }
            }
        }
        let stay = self.staying();
        l.iter_mut().filter(|p| stay.contains(&key(p))).for_each(|p| p.held = true);
        problems.retain(|p| p["why"] != "This source can't do that.");
        json!({ "packages": l, "problems": problems })
    }

    fn updates(&self, a: &Value) -> Value {
        let ((mut l, mut problems), (held, _)) = std::thread::scope(|t| {
            let h = t.spawn(|| self.ask(&Query::Held, a, &[]));
            (self.ask(&Query::Updates, a, &[]), h.join().unwrap_or_default())
        });
        l.retain(|p| {
            !held.iter().any(|h| h.source == p.source && h.id.split(':').next() == p.id.split(':').next())
        });
        self.describe(&mut l);
        let saved = self.store.get("links");
        l.extend(android::updates(&self.androids(), &self.apks(), &saved));
        if let Some(p) = &self.phone {
            l.extend(phone::updates(&self.list(p.as_ref()).unwrap_or_default(), &self.apks(), &saved));
            l.extend(self.sites().map_or(vec![], |s| phone::web_updates(&s, &saved)));
        }
        l.extend(addons::updates(&*self.runner, &addons::here(&saved), &saved));
        for (mut p, repo) in self.links_here() {
            match github::latest(&*self.runner, &repo) {
                Ok(r) if version::newer(&r.version, &p.version) => {
                    p.new_version = r.version;
                    l.push(p);
                }
                Ok(_) => {}
                Err(e) => problems.push(json!({ "source": "link", "name": p.name, "why": e.to_string() })),
            }
        }
        let stay = self.staying();
        l.retain(|p| !stay.contains(&key(p)));
        json!({ "packages": l, "problems": problems })
    }

    /// Flatpak remotes besides Flathub. Flathub's own catalog says far more about its apps.
    fn other_remotes(&self) -> Vec<String> {
        if !self.runner.has("flatpak") {
            return vec![];
        }
        let o = self.runner.read(&flatpak::remotes(), WAIT).unwrap_or_default();
        let l = flatpak::read_remotes(&o);
        let mut l: Vec<String> = l
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| text(r, "name").to_string())
            .filter(|n| n != "flathub")
            .collect();
        l.dedup();
        l
    }

    fn remote_apps(&self, name: &str) -> Result<Vec<Package>, Error> {
        let f = sources::get("flatpak").ok_or(Error::Unsupported)?;
        let o = self.runner.read(&flatpak::offers(name)?, WAIT)?;
        let mut l = f.parse(&Query::Search(name.into()), &o)?;
        for p in &mut l {
            p.what = "app".into();
            p.origin = name.into();
        }
        Ok(l)
    }

    /// Apps from everything besides Flathub that is on: what someone adds has to show up on Today too.
    fn feed(&self, a: &Value) -> Value {
        let on = |s: &str| a["only"].as_array().is_none_or(|o| o.iter().any(|x| x == s));
        let mut out = vec![];
        if self.phone.is_some() || android::ready(&*self.runner) {
            let l = fdroid::fresh(&self.apks(), &self.repos(), 9);
            out.push(json!({ "id": "droid", "title": "From the stores you added", "apps": merge::merge(l) }));
        }
        if on("flatpak") {
            for r in self.other_remotes() {
                match self.remote_apps(&r) {
                    Ok(l) => {
                        let all = l.len();
                        let apps = l.into_iter().take(6).collect();
                        out.push(json!({ "id": format!("remote:{r}"), "title": r, "all": all, "apps": merge::merge(apps) }));
                    }
                    Err(e) => log::note(&format!("{r} didn't say what it has: {e}")),
                }
            }
        }
        let desk = addons::desktop(&*self.runner);
        if !desk.is_empty() && on(desk) {
            let l = addons::browse(&*self.runner, "", "new", "", 1).unwrap_or_default();
            out.push(json!({ "id": "addons", "title": "New for your desktop", "apps": l.into_iter().take(6).collect::<Vec<_>>() }));
        }
        out.retain(|s| s["apps"].as_array().is_some_and(|l| !l.is_empty()));
        json!(out)
    }

    fn search(&self, a: &Value) -> Value {
        let q = text(a, "q");
        // The catalog has names, icons and pictures, so it is asked first; Flatpak's own search is the
        // way to look without internet.
        let flat = self.runner.has("flatpak")
            && a["only"].as_array().is_none_or(|o| o.iter().any(|x| x == "flatpak"));
        let (cards, (mut l, problems)) = std::thread::scope(|t| {
            let c = t.spawn(|| catalog::search(&*self.runner, q));
            let others = self.ask(&Query::Search(q.into()), a, &["flatpak"]);
            (c.join().unwrap_or(Err(Error::Offline)), others)
        });
        let cards = match cards {
            Ok(c) => c,
            Err(_) => {
                if flat {
                    if let Some(f) = sources::get("flatpak") {
                        let mut found = self.read(f, &Query::Search(q.into())).unwrap_or_default();
                        found.append(&mut l);
                        l = found;
                    }
                }
                vec![]
            }
        };
        if flat && !cfg!(windows) {
            let mut found: Vec<Package> =
                cards.iter().filter_map(|c| serde_json::from_value(c.clone()).ok()).collect();
            // Flathub's catalog doesn't know what other remotes have, but Flatpak does.
            let others = if cards.is_empty() { vec![] } else { self.other_remotes() };
            if let Some(f) = sources::get("flatpak").filter(|_| !others.is_empty()) {
                let more = self.read(f, &Query::Search(q.into())).unwrap_or_default();
                found.extend(more.into_iter().filter(|p| others.contains(&p.origin)));
            }
            found.append(&mut l);
            l = found;
        }
        for p in l.iter_mut().filter(|p| p.what.is_empty()) {
            p.what = what(&p.source).into();
        }
        let words = q.to_lowercase();
        l.extend(
            fluid::all()
                .into_iter()
                .filter(|x| [x.name, x.summary, x.repo].iter().any(|t| t.to_lowercase().contains(&words)))
                .filter(|_| words.len() > 1)
                .map(|x| fluid::package(x, "", "")),
        );
        if a["only"].as_array().is_none_or(|o| o.iter().any(|x| x == "web")) {
            l.extend(web::search(q, self.phone.is_some()));
        }
        if (self.phone.is_some() || android::ready(&*self.runner))
            && a["only"].as_array().is_none_or(|o| o.iter().any(|x| x == "fdroid"))
        {
            l.extend(fdroid::search(&self.apks(), q));
        }
        let desk = addons::desktop(&*self.runner);
        if !desk.is_empty() && a["only"].as_array().is_none_or(|o| o.iter().any(|x| x == desk)) {
            let found = addons::browse(&*self.runner, "", "", q, 1).unwrap_or_default();
            l.extend(found.into_iter().filter_map(|v| serde_json::from_value::<Package>(v).ok()));
        }
        let mut m = merge::merge(l);
        // The same app from a package manager borrows the catalog's icon, words and type.
        let by: HashMap<String, &Value> = cards.iter().map(|c| (merge::plain(text(c, "name")), c)).collect();
        for x in &mut m {
            if x.from.iter().all(|p| merge::open_to_all(&p.source)) {
                continue;
            }
            if let Some(c) = by.get(&merge::plain(&x.name)) {
                x.flathub = text(c, "flathub").into();
                x.extra = json!({ "dev": c["dev"], "foss": c["foss"], "license": c["license"], "verified": c["verified"] });
                x.name = text(c, "name").into();
                x.icon = text(c, "icon").into();
                x.what = text(c, "type").into();
                if !text(c, "summary").is_empty() {
                    x.summary = text(c, "summary").into();
                }
            }
        }
        merge::rank(&mut m, q);
        let all = m.len();
        m.truncate(MOST);
        json!({ "results": m, "all": all, "problems": problems })
    }

    /// One app in full. With a catalog id the catalog answers, otherwise the source's own tool.
    fn details(&self, a: &Value) -> Result<Value, Error> {
        let (src, id) = (text(a, "source"), text(a, "id"));
        let flathub = match text(a, "flathub") {
            "" if src == "flatpak" && matches!(text(a, "origin"), "" | "flathub") => Some(id),
            "" => None,
            f => Some(f),
        };
        if let Some(f) = flathub {
            match catalog::details(&*self.runner, f) {
                Ok(v) => return Ok(v),
                Err(e) if src.is_empty() => return Err(e),
                Err(_) => {}
            }
        }
        if src == "web" {
            let u = web::check(id)?;
            let t = if self.phone.is_some() {
                "An app of its own on your phone, which your browser runs. You find it among your other apps, and you sign in like in the browser. It's the website itself, so it is always current."
            } else {
                "Opens in a window of its own, with its own icon in your app menu. It's the website itself, so there is nothing to update, and you sign in like in a browser."
            };
            return Ok(json!({ "text": t, "home": u, "way": self.way(&u) }));
        }
        if src == "kde" || src == "gnome" {
            return addons::details(&*self.runner, src, id);
        }
        if fdroid::is(src) {
            return self
                .apks()
                .iter()
                .find(|a| a.id == id && fdroid::source(&a.repo) == src)
                .map(fdroid::details)
                .ok_or_else(|| {
                    Error::Failed(
                        "The Android catalogs don't have this app, so there is no description.".into(),
                    )
                });
        }
        if src == "fluid" || src == "link" {
            let repo = fluid::get(id)
                .map(|f| f.repo.to_string())
                .or_else(|| github::repo(id))
                .ok_or(Error::Unsupported)?;
            let r = github::latest(&*self.runner, &repo)?;
            let f = assets::pick(&r.files, assets::Os::here(), assets::Arch::here(), None);
            return Ok(
                json!({ "version": r.version, "text": fluid::get(id).map_or("", |f| f.summary), "releases": [{ "version": r.version, "text": r.notes }], "home": format!("https://github.com/{repo}"), "code": format!("https://github.com/{repo}"), "download": f.map(|f| f.size), "file": f.map(|f| f.name.clone()), "foss": fluid::get(id).map(|_| true), "license": fluid::get(id).map(|_| "Apache-2.0"), "dev": repo.split('/').next() }),
            );
        }
        let s = source(src)?;
        let l = self.read(s, &Query::Info(id.into()))?;
        Ok(info::read(l.first().map_or("", |p| &p.summary)))
    }

    // ---- Fluid apps, links and catalogs ----

    /// The Fluid apps with what is installed, what is new, and the file that fits this device.
    fn fluid(&self, check: bool) -> Value {
        let menu = Menu::read(&self.dirs);
        // Apps from an older FluidStore, and updated ones, get the icon they come with.
        if check && cfg!(target_os = "linux") {
            std::thread::scope(|t| {
                for e in menu.entries.iter().filter(|e| !e.repo.is_empty()) {
                    t.spawn(|| github::own_look(&e.path));
                }
            });
        }
        if check {
            // Apps that came out after this FluidStore. Without an answer, the ones from last time stay.
            match hub::own(&*self.runner, &self.store.get("own")) {
                Ok(l) => {
                    fluid::learn(&l);
                    if l != self.store.get("own") {
                        let _ = self.store.change("own", |o| *o = l);
                    }
                }
                Err(e) => log::note(&format!("Couldn't look for new Fluid apps: {e}")),
            }
        }
        let apps = fluid::all();
        let latest: Vec<Option<Result<github::Release, Error>>> = if !check {
            apps.iter().map(|_| None).collect()
        } else {
            std::thread::scope(|t| {
                let h: Vec<_> =
                    apps.iter().map(|a| t.spawn(move || github::latest(&*self.runner, a.repo))).collect();
                h.into_iter().map(|h| Some(h.join().unwrap_or(Err(Error::Offline)))).collect()
            })
        };
        let stay = self.staying();
        let phone = self.phone.as_ref().map(|p| p.list().unwrap_or_default());
        let l = apps.iter().zip(latest).map(|(a, r)| {
            let here = match &phone {
                Some(l) => l.iter().find(|i| Some(i.id.as_str()) == phone::fluid(a.id)).map(|i| fluid::Here {
                    version: i.version.clone(),
                    ..Default::default()
                }),
                None => fluid::here(a, &menu),
            };
            // Without an answer nobody knows if there is a file for this device. A missing release is an answer.
            let known = match &r {
                Some(Err(Error::Failed(m))) => m.contains("404"),
                r => matches!(r, Some(Ok(_))),
            };
            let (new, file, why) = match r {
                Some(Ok(r)) => (r.version.clone(), assets::pick(&r.files, assets::Os::here(), assets::Arch::here(), None).cloned(), None),
                Some(Err(e)) => (String::new(), None, Some(e.to_string())),
                None => (String::new(), None, None),
            };
            let mut old = here.as_ref().map(|h| h.version.clone()).unwrap_or_default();
            let mut update = !old.is_empty() && !new.is_empty() && version::newer(&new, &old);
            // Many launcher entries don't say their version, or keep an old one. An AppImage exactly as
            // big as the newest one is the newest one; any other size means an update is waiting.
            let size = here.as_ref().and_then(|h| h.size());
            if let (Some(have), Some(f)) = (size, &file) {
                if have == f.size {
                    (old, update) = (new.clone(), false);
                } else if old.is_empty() {
                    update = f.name.to_lowercase().ends_with(".appimage");
                }
            }
            // FluidStore can replace an AppImage or run a Windows installer. A .deb updates itself.
            let ours = cfg!(windows) || phone.is_some() || here.is_none() || size.is_some();
            let held = stay.contains(&format!("fluid:{}", a.id));
            let app = Package { held, ..fluid::package(a, &old, &new) };
            json!({ "app": app, "installed": here.is_some(), "update": update && ours && !held, "file": file, "can": ours && file.is_some(), "known": known, "problem": why })
        });
        json!(l.collect::<Vec<_>>())
    }

    /// Apps installed from links, with their project.
    fn links_here(&self) -> Vec<(Package, String)> {
        let l = self.store.get("links");
        let l = l.as_array().cloned().unwrap_or_default();
        if cfg!(windows) {
            let have = fluid::installed_windows();
            return l
                .iter()
                .filter(|x| x["repo"].is_string())
                .filter_map(|x| {
                    let w = have
                        .iter()
                        .find(|w| w.0.to_lowercase().starts_with(&text(x, "name").to_lowercase()))?;
                    Some((
                        Package {
                            source: "link".into(),
                            id: text(x, "repo").into(),
                            name: text(x, "name").into(),
                            version: w.1.clone(),
                            what: "app".into(),
                            opens: true,
                            ..Default::default()
                        },
                        text(x, "repo").to_string(),
                    ))
                })
                .collect();
        }
        if let Some(p) = &self.phone {
            // Without the catalogs, so only apps from links are left with a project.
            let l = phone::here(&p.list().unwrap_or_default(), &[], &self.store.get("links"));
            return l.into_iter().filter(|p| p.source == "link").map(|p| (p.clone(), p.id)).collect();
        }
        let menu = Menu::read(&self.dirs);
        menu.entries
            .iter()
            .filter(|e| {
                !e.repo.is_empty()
                    && !fluid::all().iter().any(|a| a.repo == e.repo)
                    && github::appimage(e).is_some_and(|p| p.is_file())
            })
            .map(|e| {
                (
                    Package {
                        source: "link".into(),
                        id: e.repo.clone(),
                        name: e.name.clone(),
                        summary: e.comment.clone(),
                        version: e.version.clone(),
                        what: "app".into(),
                        icon: menu.icon(&e.icon),
                        opens: true,
                        ..Default::default()
                    },
                    e.repo.clone(),
                )
            })
            .collect()
    }

    /// Looks at a link before anything is installed.
    fn link(&self, url: &str) -> Result<Value, Error> {
        let repo = github::repo(url).ok_or_else(|| {
            Error::Failed("That isn't a GitHub project. Paste a link like github.com/someone/app.".into())
        })?;
        let r = github::latest(&*self.runner, &repo).map_err(|e| match e {
            Error::Failed(m) if m.contains("404") => {
                Error::Failed("That project has no releases to install.".into())
            }
            e => e,
        })?;
        let f = assets::pick(&r.files, assets::Os::here(), assets::Arch::here(), None);
        let fits = f.is_some_and(|f| hub::fits(&f.name, self.os()));
        Ok(
            json!({ "repo": repo, "name": repo.split('/').nth(1), "version": r.version, "files": r.files.len(), "file": f.filter(|_| fits) }),
        )
    }

    fn os(&self) -> assets::Os {
        if self.phone.is_some() {
            assets::Os::Android
        } else {
            assets::Os::here()
        }
    }

    /// Apps for this device on GitHub: by words, from one person, or both.
    fn on_github(&self, a: &Value) -> Result<Value, Error> {
        let (q, who) = (text(a, "q").trim(), text(a, "user"));
        let mut l = if who.is_empty() {
            hub::find(&*self.runner, q, self.os())?
        } else {
            hub::of(&*self.runner, who)?
        };
        if !who.is_empty() {
            let words = q.to_lowercase();
            l.retain(|p| {
                let t = format!("{} {}", p.name, p.about).to_lowercase();
                words.split_whitespace().all(|w| t.contains(w))
            });
        }
        let seen = hub::look(&*self.runner, &l, &[self.os()]);
        let quiet = seen.iter().filter(|s| s.is_none()).count();
        if quiet == l.len() && quiet > 0 {
            return Err(Error::Failed("GitHub didn't answer. Try again in a few minutes.".into()));
        }
        let ours = fluid::all();
        let apps = l.iter().zip(&seen).filter_map(|(p, v)| {
            let v = v.as_ref()?.as_ref()?;
            if let Some(f) = ours.iter().chain([&&fluid::SELF]).find(|f| f.repo.eq_ignore_ascii_case(&p.repo))
            {
                return Some(json!(fluid::package(f, "", "")));
            }
            let mut x = json!(Package {
                source: "link".into(),
                id: p.repo.clone(),
                name: p.name.clone(),
                summary: p.about.clone(),
                version: v.clone(),
                what: "app".into(),
                icon: p.icon.clone(),
                opens: true,
                ..Default::default()
            });
            x["dev"] = p.repo.split('/').next().into();
            if !p.license.is_empty() {
                x["license"] = p.license.clone().into();
                x["foss"] = true.into();
            }
            Some(x)
        });
        Ok(json!({ "apps": apps.collect::<Vec<_>>(), "looked": l.len(), "quiet": quiet }))
    }

    /// Someone's list of apps, from a web address.
    fn catalog(&self, url: &str) -> Result<Value, Error> {
        if !url.starts_with("https://") {
            return Err(Error::Failed("The link has to start with https://".into()));
        }
        read_catalog(&self.runner.fetch(url, None)?)
    }

    // ---- changing ----

    /// Small changes that need no progress bar.
    fn quick(&self, p: &Plan) -> Result<Value, Error> {
        self.runner.change(p, &mut |_| {}, &AtomicBool::new(false)).map(|_| Value::Null)
    }

    fn plan(&self, a: &Value) -> Result<Plan, Error> {
        let id = text(a, "id").to_string();
        let with: Vec<&str> = a["with"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if text(a, "source") == "system" && text(a, "action") == "update-all" {
            return sources::together(&with);
        }
        let mut p = source(text(a, "source"))?.act(&match text(a, "action") {
            "install" if exact(a) && text(a, "source") != "flatpak" => {
                Action::Exact { id, origin: text(a, "origin").into(), version: text(a, "version").into() }
            }
            "install" => Action::Install { id, origin: text(a, "origin").into() },
            "update" => Action::Update { id },
            "update-all" => Action::UpdateAll,
            "refresh" => Action::Refresh,
            "remove" => Action::Remove { id, purge: a["purge"].as_bool().unwrap_or(false) },
            _ => return Err(Error::Unsupported),
        })?;
        // Several at once with one password. Every tool that asks for one takes names at the end.
        if text(a, "action") == "update" && p.args.last().is_some_and(|x| x == text(a, "id")) {
            for id in a["ids"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if id != text(a, "id") {
                    p.args.push(crate::source::check_id(id)?.into());
                }
            }
        }
        Ok(p)
    }

    /// Makes one change: {job, source, action, id, origin, purge, name}. `tell` hears about every step.
    pub fn job(&self, a: &Value, tell: &mut dyn FnMut(Progress)) -> Result<Value, Error> {
        let (job, src, id) =
            (text(a, "job").to_string(), text(a, "source").to_string(), text(a, "id").to_string());
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut l = self.stops.lock().unwrap();
            if self.leaving.load(Ordering::Relaxed) {
                return Err(Error::Failed("FluidStore is restarting. Try again in a moment.".into()));
            }
            l.insert(job.clone(), stop.clone());
        }
        // Android shows one question at a time, so on a phone everything takes turns.
        let lane = if self.phone.is_some() {
            "android".into()
        } else if own_source(&src) && !fdroid::is(&src) {
            format!("{src}:{id}")
        } else if fdroid::is(&src) {
            "android".into()
        } else {
            src.clone()
        };
        let lane = self.busy.lock().unwrap().entry(lane).or_default().clone();
        let r = {
            // Waiting for a turn can be stopped too.
            let mut said = false;
            let _mine = loop {
                match lane.try_lock() {
                    Ok(g) => break Some(g),
                    Err(std::sync::TryLockError::Poisoned(e)) => break Some(e.into_inner()),
                    Err(_) if stop.load(Ordering::Relaxed) => break None,
                    Err(_) => {}
                }
                if !std::mem::replace(&mut said, true) {
                    tell(Progress { step: "Waiting for its turn".into(), ..Default::default() });
                }
                std::thread::sleep(std::time::Duration::from_millis(60));
            };
            if stop.load(Ordering::Relaxed) {
                Err(Error::Stopped)
            } else if src == "self" {
                self.itself(text(a, "to"), tell, &stop)
            } else if src == "web" {
                self.website(a, tell, &stop)
            } else if src == "kde" || src == "gnome" {
                self.addon(a, tell, &stop)
            } else if fdroid::is(&src) {
                self.android(a, tell, &stop)
            } else if src == "fluid" || src == "link" {
                self.release(a, tell, &stop)
            } else {
                self.package(a, tell, &stop)
            }
        };
        self.stops.lock().unwrap().remove(&job);
        log::note(&format!(
            "{} {src} {id}: {}",
            text(a, "action"),
            r.as_ref().map_or_else(|e| format!("failed: {e}"), |_| "done".into())
        ));
        if r.is_ok() && !["refresh", "setup", "play", "number"].contains(&text(a, "action")) {
            let what = match text(a, "action") {
                "install" => "Installed",
                "remove" => "Removed",
                _ => "Updated",
            };
            let name = Some(text(a, "name")).filter(|n| !n.is_empty()).unwrap_or(&id);
            self.store.note(what, &src, &id, name);
        }
        r
    }

    /// Whether FluidStore may restart now: only when no change is running. If so, no new one starts either.
    pub fn leave(&self) -> bool {
        let l = self.stops.lock().unwrap();
        let ok = l.is_empty();
        self.leaving.store(ok, Ordering::Relaxed);
        ok
    }

    /// The restart didn't happen after all.
    pub fn remain(&self) {
        self.leaving.store(false, Ordering::Relaxed);
    }

    /// A change through a package manager.
    fn package(&self, a: &Value, tell: &mut dyn FnMut(Progress), stop: &AtomicBool) -> Result<Value, Error> {
        let mut p = self.plan(a)?;
        if p.admin && self.alone.load(Ordering::Relaxed) && !run::is_root() {
            return Err(Error::Failed("This needs your password, so it waits for you.".into()));
        }
        if text(a, "source") != "system" {
            self.let_go(a, tell, stop)?;
        }
        match self.runner.change(&p, tell, stop) {
            // Some tools only find out on the way that this needs an administrator. Then the system asks.
            Err(Error::Failed(why))
                if !p.admin
                    && run::refused(&why)
                    && ["flatpak", "npm", "fwupd"].contains(&text(a, "source"))
                    && cfg!(target_os = "linux")
                    && !self.alone.load(Ordering::Relaxed) =>
            {
                log::note("it needs an administrator, so the system asks for the password");
                tell(Progress { step: "Waiting for your password".into(), ..Default::default() });
                p.admin = true;
                self.runner.change(&p, tell, stop)?;
            }
            r => r?,
        }
        if text(a, "action") == "install" && exact(a) {
            let (s, id) = (source(text(a, "source"))?, text(a, "id"));
            if text(a, "source") == "flatpak" {
                self.runner.change(&flatpak::exact(id, text(a, "build"))?, tell, stop)?;
            }
            // An exact version is meant to stay, so the next Update all skips it.
            if s.can().contains(&Can::Hold) {
                self.runner.change(&s.act(&Action::Hold { id: id.into(), on: true })?, tell, stop)?;
            }
        }
        Ok(Value::Null)
    }

    fn addon(&self, a: &Value, tell: &mut dyn FnMut(Progress), stop: &AtomicBool) -> Result<Value, Error> {
        let (src, id, saved) = (text(a, "source"), text(a, "id"), self.store.get("links"));
        let dir = self.cache.clone().unwrap_or_else(|| std::env::temp_dir().join("fluidstore"));
        let new = match text(a, "action") {
            "install" | "update" => addons::install(&*self.runner, a, &dir, &saved, tell, stop)?,
            "remove" => addons::remove(&*self.runner, src, id, &saved, tell, stop).map(|_| Value::Null)?,
            _ => return Err(Error::Unsupported),
        };
        if src == "kde" {
            let _ = self.store.change("links", |l| {
                if let Some(l) = l.as_array_mut() {
                    l.retain(|x| x["kde"] != id);
                    l.extend(Some(new.clone()).filter(|n| !n.is_null()));
                }
            });
        }
        Ok(json!({ "version": new["version"] }))
    }

    // ---- staying on a version, for sources without a tool that can do it ----

    fn staying(&self) -> Vec<String> {
        let l = self.store.get("links");
        l.as_array().into_iter().flatten().filter_map(|x| x["stay"].as_str().map(String::from)).collect()
    }

    fn stay(&self, key: &str, on: bool) {
        let _ = self.store.change("links", |l| {
            if let Some(l) = l.as_array_mut() {
                l.retain(|x| x["stay"] != key);
                if on {
                    l.push(json!({ "stay": key }));
                }
            }
        });
    }

    // ---- a list of everything here, for another computer ----

    /// Fills in what is needed to get the same build again: {keys: ["source:id", …]}.
    fn snapshot(&self, a: &Value) -> Value {
        let ids = a["ids"].as_array().cloned().unwrap_or_default();
        let mut out = serde_json::Map::new();
        for id in ids.iter().filter_map(Value::as_str).take(500) {
            let commit = flatpak::commit(id)
                .and_then(|p| self.runner.read(&p, Duration::from_secs(10)))
                .unwrap_or_default();
            if flatpak::build_ok(commit.trim()) {
                out.insert(id.into(), json!(commit.trim()));
            }
        }
        Value::Object(out)
    }

    /// System packages someone asked for, without what only came along with them.
    fn by_hand(&self) -> Vec<String> {
        let ask = |p: &str, a: &[&str]| {
            let o = self.runner.read(&Plan::new(p, a), WAIT).unwrap_or_default();
            o.lines()
                .filter_map(|l| l.split([' ', ':']).next())
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect::<Vec<_>>()
        };
        if self.runner.has("apt-mark") {
            ask("apt-mark", &["showmanual"])
        } else if self.runner.has("dnf") {
            ask("dnf", &["repoquery", "--userinstalled", "--qf", "%{name}\n"])
        } else if self.runner.has("pacman") {
            ask("pacman", &["-Qqe"])
        } else {
            vec![]
        }
    }

    /// Swaps the command line program for the newest one. The signed list of hashes decides.
    fn itself(&self, to: &str, tell: &mut dyn FnMut(Progress), stop: &AtomicBool) -> Result<Value, Error> {
        let r = github::latest(&*self.runner, fluid::SELF.repo)?;
        let f = cli_file().and_then(|n| r.files.iter().find(|f| f.name == n)).ok_or(Error::Unsupported)?;
        let want = github::expected(&*self.runner, &r, f, fluid::SELF.key)?;
        let to = PathBuf::from(to);
        let new = to.with_extension("new");
        let io = |e: std::io::Error| {
            Error::Failed(if e.kind() == std::io::ErrorKind::PermissionDenied {
                format!("{} belongs to an administrator. Run: sudo fluidstore self-update", to.display())
            } else {
                e.to_string()
            })
        };
        std::fs::File::create(&new).map_err(io)?;
        let done = self.runner.download(&f.url, &new, tell, stop).and_then(|got| {
            if got != want {
                return Err(Error::Failed(
                    "The download doesn't match the signed list, so it was thrown away.".into(),
                ));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(io)?;
            }
            // Windows doesn't let go of a running program, but lets it be renamed.
            if cfg!(windows) {
                let _ = std::fs::remove_file(to.with_extension("old"));
                std::fs::rename(&to, to.with_extension("old")).map_err(io)?;
            }
            std::fs::rename(&new, &to).map_err(io)
        });
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        done.map(|_| json!({ "version": r.version }))
    }

    // ---- GitHub ----

    /// {do: "state" | "token" | "tool" | "out"}. The answer never holds the token.
    fn github(&self, a: &Value) -> Result<Value, Error> {
        let file = self.store.dir().map(|d| d.join(TOKEN));
        let save = |t: &str| -> Result<(), Error> {
            let io = |e: std::io::Error| Error::Failed(format!("The sign-in couldn't be saved: {e}"));
            let Some(f) = &file else { return Ok(()) };
            let _ = std::fs::remove_file(f);
            if t.is_empty() {
                return Ok(());
            }
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            o.open(f).and_then(|mut f| std::io::Write::write_all(&mut f, t.as_bytes())).map_err(io)
        };
        let token = match text(a, "do") {
            "out" => {
                self.runner.github("");
                save("")?;
                return Ok(json!({ "on": false, "tool": self.runner.has("gh") }));
            }
            "token" => text(a, "token").trim().to_string(),
            "tool" => self
                .runner
                .read(&Plan::new("gh", &["auth", "token"]), Duration::from_secs(15))
                .map_err(|_| {
                    Error::Failed("The GitHub command line tool isn't signed in on this computer.".into())
                })?
                .trim()
                .to_string(),
            _ => {
                let on = file.as_ref().is_some_and(|f| f.is_file());
                let mut v = json!({ "on": on, "tool": self.runner.has("gh") });
                if let Ok(t) = self.runner.fetch("https://api.github.com/rate_limit", None) {
                    let l: Value = serde_json::from_str(&t).unwrap_or_default();
                    v["left"] = l["resources"]["core"]["remaining"].clone();
                    v["limit"] = l["resources"]["core"]["limit"].clone();
                }
                if on {
                    v["name"] = self.github_name().unwrap_or_default().into();
                }
                return Ok(v);
            }
        };
        if token.len() < 20
            || token.len() > 400
            || !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(Error::Failed(
                "That doesn't look like a GitHub token. It usually starts with github_pat_ or ghp_.".into(),
            ));
        }
        self.runner.github(&token);
        match self.github_name() {
            Ok(n) => {
                save(&token)?;
                Ok(json!({ "on": true, "name": n, "tool": self.runner.has("gh") }))
            }
            Err(e) => {
                let old = file.and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
                self.runner.github(old.trim());
                Err(e)
            }
        }
    }

    fn github_name(&self) -> Result<String, Error> {
        let t = self.runner.fetch("https://api.github.com/user", None)?;
        let v: Value = serde_json::from_str(&t).map_err(|e| Error::Unreadable(e.to_string()))?;
        Ok(text(&v, "login").to_string())
    }

    // ---- Android catalogs ----

    /// An app's icon from one of the stores, as a data address. Kept on the disk, so it loads once.
    fn picture(&self, url: &str) -> Result<String, Error> {
        use base64::Engine as _;
        use sha2::Digest as _;
        let no = || Error::Failed("not an icon".into());
        let known = [
            "https://dl.flathub.org/",
            "https://extensions.gnome.org/",
            "https://avatars.githubusercontent.com/",
        ];
        let ours = known.iter().any(|h| url.starts_with(h))
            || self
                .repos()
                .iter()
                .any(|r| url.strip_prefix(r.url.trim_end_matches('/')).is_some_and(|x| x.starts_with('/')));
        if !ours || url.contains("..") {
            return Err(no());
        }
        let dir = self.cache.clone().unwrap_or_else(|| std::env::temp_dir().join("fluidstore")).join("icons");
        std::fs::create_dir_all(&dir).map_err(|_| no())?;
        let name: String = sha2::Sha256::digest(url).iter().map(|b| format!("{b:02x}")).collect();
        let file = dir.join(name);
        if !file.is_file() {
            self.runner.download(url, &file, &mut |_| {}, &AtomicBool::new(false))?;
        }
        let b = std::fs::read(&file).map_err(|_| no())?;
        let kind = match b.as_slice() {
            [0x89, b'P', b'N', b'G', ..] => "png",
            [0xff, 0xd8, 0xff, ..] => "jpeg",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
            b if b.len() < 2 << 20 && String::from_utf8_lossy(&b[..b.len().min(600)]).contains("<svg") => {
                "svg+xml"
            }
            _ => "",
        };
        if kind.is_empty() || b.len() > 2 << 20 {
            let _ = std::fs::remove_file(&file);
            return Err(no());
        }
        Ok(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
    }

    fn repos(&self) -> Vec<fdroid::Repo> {
        fdroid::repos(&self.store.get("repos"), self.phone.is_some())
    }

    /// Remembers one catalog, or forgets it.
    fn repo(&self, new: &Value, gone: bool) -> Result<(), Error> {
        self.store
            .change("repos", |l| {
                if !l.is_array() {
                    *l = json!([]);
                }
                let l = l.as_array_mut().unwrap();
                let at = l.iter().position(|r| r["id"] == new["id"]);
                match (at, gone) {
                    (Some(i), true) => drop(l.remove(i)),
                    (Some(i), false) => {
                        new.as_object().into_iter().flatten().for_each(|(k, v)| l[i][k] = v.clone())
                    }
                    (None, false) => l.push(new.clone()),
                    _ => {}
                }
            })
            .map_err(Error::Failed)?;
        *self.apks.lock().unwrap() = None;
        Ok(())
    }

    // ---- automatic updates ----

    /// One look without a window: installs what the person allowed and says what is left.
    pub fn background(&self) {
        self.alone.store(true, Ordering::Relaxed);
        let set = self.store.get("settings");
        let c = auto::choice(&set);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        if !auto::due(set["checked"].as_f64().unwrap_or(0.0), now, c.every) {
            return;
        }
        log::note("background: looking for updates");
        let root = run::is_root();
        if root && c.install {
            // On a server nothing else keeps the package lists fresh.
            for s in self.ready().filter(|s| s.can().contains(&Can::Refresh) && s.admin()) {
                let _ = self
                    .job(&json!({ "job": "bg-refresh", "source": s.id(), "action": "refresh" }), &mut |_| {});
            }
        }
        let mut l = self.offered(&c.off);
        let mut done = vec![];
        if root && c.install {
            let admin = |p: &Package| sources::get(&p.source).is_some_and(|s| s.admin());
            let mut with: Vec<&str> = l.iter().filter(|p| admin(p)).map(|p| p.source.as_str()).collect();
            with.dedup();
            let a = json!({ "job": "bg-system", "source": "system", "action": "update-all", "with": with, "name": "System updates" });
            if !with.is_empty() && self.job(&a, &mut |_| {}).is_ok() {
                done.extend(l.iter().filter(|p| admin(p)).map(|p| p.name.clone()));
                l.retain(|p| !admin(p));
            }
        }
        let mine: Vec<Package> = l
            .iter()
            .filter(|p| auto::quiet(&p.source) && (c.install || c.keep.contains(&key(p))))
            .cloned()
            .collect();
        for p in mine {
            let a = json!({ "job": format!("bg-{}", key(&p)), "source": p.source, "action": "update", "id": p.id, "name": p.name });
            if self.job(&a, &mut |_| {}).is_ok() {
                l.retain(|x| key(x) != key(&p));
                done.push(p.name);
            }
        }
        let _ = self.store.change("settings", |s| s["checked"] = json!(now));
        if c.tell && !(done.is_empty() && l.is_empty()) {
            let names = |l: &[String]| match l {
                [a] => a.clone(),
                [a, b] => format!("{a} and {b}"),
                [a, b, r @ ..] => format!("{a}, {b} and {} more", r.len()),
                [] => String::new(),
            };
            let left: Vec<String> = l.iter().map(|p| p.name.clone()).collect();
            let (title, body) = if left.is_empty() {
                ("Your apps were updated".to_string(), names(&done))
            } else {
                let t = if left.len() == 1 {
                    "1 update is ready".into()
                } else {
                    format!("{} updates are ready", left.len())
                };
                (
                    t,
                    if done.is_empty() {
                        names(&left)
                    } else {
                        format!("{}. Already updated: {}", names(&left), names(&done))
                    },
                )
            };
            // Without a desktop this is what the system's journal keeps.
            println!("{title}: {body}");
            auto::notify(&*self.runner, &title, &body);
        }
    }

    /// Every update from the sources that are on.
    fn offered(&self, off: &[String]) -> Vec<Package> {
        let on: Vec<&str> = self.ready().map(|s| s.id()).filter(|s| !off.iter().any(|o| o == s)).collect();
        let v = self.updates(&json!({ "only": on }));
        let mut l: Vec<Package> = serde_json::from_value(v["packages"].clone()).unwrap_or_default();
        for x in self.fluid(true).as_array().into_iter().flatten().filter(|x| x["update"] == true) {
            l.extend(serde_json::from_value::<Package>(x["app"].clone()));
        }
        l
    }

    /// The Android catalogs, read from the disk the first time someone asks.
    fn apks(&self) -> Arc<Vec<fdroid::Apk>> {
        let mut g = self.apks.lock().unwrap();
        g.get_or_insert_with(|| {
            Arc::new(
                self.cache
                    .as_ref()
                    .filter(|_| android::possible() || self.phone.is_some())
                    .map(|d| fdroid::load(d, &self.repos()))
                    .unwrap_or_default(),
            )
        })
        .clone()
    }

    /// The first page of Android apps. It is kept as it was, so it is there at once the next time.
    fn front(&self) -> (Value, Value) {
        let Some(dir) = &self.cache else { return (json!(0), json!([])) };
        let (at, mark) = (dir.join("android-front.json"), fdroid::mark(dir, &self.repos()));
        let ready = self.apks.try_lock().is_ok_and(|g| g.is_some());
        if !ready {
            let old = std::fs::read(&at).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            if let Some(v) = old.filter(|v| v["mark"] == mark.as_str()) {
                return (v["apps"].clone(), v["groups"].clone());
            }
        }
        let l = self.apks();
        let (n, groups) = (json!(l.len()), fdroid::browse(&l, "", 6));
        if !l.is_empty() {
            let _ = std::fs::write(&at, json!({ "mark": mark, "apps": n, "groups": groups }).to_string());
        }
        (n, groups)
    }

    fn list(&self, p: &dyn phone::Phone) -> Result<Vec<phone::Installed>, Error> {
        let l = p.list()?;
        self.seen.lock().unwrap().clone_from(&l);
        Ok(l)
    }

    /// What one app can reach and where it comes from. `full` also asks the source about its maker.
    fn reach(&self, a: &Value, full: bool) -> Result<Value, Error> {
        use reach::fact;
        let (src, id, here) = (text(a, "source"), text(a, "id"), a["here"] == true);
        if let Some(p) = self.phone.as_ref().filter(|_| src != "web") {
            if self.seen.lock().unwrap().is_empty() {
                self.list(p.as_ref())?;
            }
            let pkg = self.package_name(src, id).unwrap_or_else(|_| id.into());
            let have = self.seen.lock().unwrap().iter().find(|x| x.id == pkg).cloned();
            return Ok(self.reach_android(src, id, have, p.sdk(), full));
        }
        if fdroid::is(src) {
            return Ok(self.reach_android(src, id, None, 33, full));
        }
        let dev = text(a, "dev").to_string();
        let name = source(src).map(|s| s.name().to_string()).unwrap_or_default();
        let maker = |k: &str| vec![(k.to_string(), dev.clone()), ("Got from".to_string(), name.clone())];
        Ok(match src {
            "flatpak" => {
                let hub = matches!(text(a, "origin"), "" | "flathub") && !id.contains('/');
                let get = |what: &str| -> Value {
                    let u = format!(
                        "https://flathub.org/api/v2/{what}/{}",
                        crate::source::check_id(id).unwrap_or("x")
                    );
                    let t = self.runner.fetch(&u, None).unwrap_or_default();
                    serde_json::from_str(&t).unwrap_or_default()
                };
                let sum = if hub && (full || !here) { get("summary") } else { Value::Null };
                let ctx = if here {
                    reach::Context::installed(&self.runner.read(&flatpak::show(id)?, WAIT)?)
                } else if sum["metadata"]["permissions"].is_object() {
                    reach::Context::flathub(&sum["metadata"]["permissions"])
                } else {
                    return Err(Error::Failed(
                        "Its source doesn't say what it can reach before it is installed.".into(),
                    ));
                };
                let mut v = reach::flatpak(&ctx);
                if !full {
                    return Ok(v);
                }
                let escapes = v["perms"]["escape"][0] == "yes";
                let mut l = vec![
                    fact(
                        true,
                        "Runs in its own box",
                        "Flatpak keeps it apart from your system and your other apps",
                    ),
                    if escapes {
                        fact(
                            false,
                            "The box can be opened from inside",
                            "It may start programs outside its box",
                        )
                    } else {
                        fact(
                            true,
                            "The box can't be opened from inside",
                            "It may not start programs outside its box",
                        )
                    },
                ];
                if v["perms"]["keys"][0] == "yes" {
                    l.push(fact(
                        false,
                        "Can use the older X11",
                        "Through X11, apps can see each other's windows and what you type",
                    ));
                }
                let run = text(&sum["metadata"], "runtimeName");
                if !run.is_empty() {
                    let old = sum["metadata"]["runtimeIsEol"] == true;
                    l.push(if old {
                        fact(false, "Its base system gets no more fixes", run)
                    } else {
                        fact(true, "Its base system still gets fixes", run)
                    });
                }
                let mut from = maker("Maker");
                if hub {
                    let m = &get("appstream")["metadata"];
                    let sure = |k: &str| &m[format!("flathub::verification::{k}")];
                    let yes = *sure("verified") == true || *sure("verified") == "true";
                    let site = sure("website").as_str().unwrap_or("");
                    if m.is_object() || !sum.is_null() {
                        l.insert(
                            0,
                            if yes {
                                fact(
                                    true,
                                    "Published by its maker",
                                    if site.is_empty() {
                                        "Flathub checked who publishes it".into()
                                    } else {
                                        format!("Flathub checked that they own {site}")
                                    },
                                )
                            } else {
                                fact(
                                    false,
                                    "Not confirmed by its maker",
                                    "Flathub hasn't checked who publishes it. Often that is a volunteer",
                                )
                            },
                        );
                    }
                    from.push(("Published on".into(), "Flathub".into()));
                    from.push(("Build recipe".into(), format!("https://github.com/flathub/{id}")));
                } else {
                    from.push(("Published on".into(), text(a, "origin").into()));
                }
                from.push(("Base system".into(), run.into()));
                if hub {
                    l.push(fact(
                        true,
                        "Downloads are signed",
                        "Flatpak checks Flathub's signature before it installs anything",
                    ));
                }
                v = reach::page(v, l, from);
                v
            }
            "snap" => {
                let id = crate::source::check_id(id)?;
                // The Snap Store knows the maker and what the app wants, also before it is here.
                let info: Value = if full || !here {
                    let u = format!(
                        "https://api.snapcraft.io/v2/snaps/info/{id}?fields=publisher,license,store-url,confinement,snap-yaml"
                    );
                    serde_json::from_str(&self.runner.fetch(&u, None).unwrap_or_default()).unwrap_or_default()
                } else {
                    Value::Null
                };
                let new = &info["channel-map"][0];
                let has = |l: &str| l.split_whitespace().next() == Some(id);
                let classic = if here {
                    let list = self.runner.read(&Plan::new("snap", &["list", id]), WAIT).unwrap_or_default();
                    list.lines().any(|l| has(l) && l.contains("classic"))
                } else {
                    new["confinement"] == "classic"
                };
                let mut v = if classic {
                    reach::snap("", true)
                } else if here {
                    reach::snap(&self.runner.read(&Plan::new("snap", &["connections", id]), WAIT)?, false)
                } else if let Some(y) = new["snap-yaml"].as_str() {
                    reach::snap_wants(y)
                } else {
                    json!({ "box": "snap", "perms": Value::Null })
                };
                if !full {
                    return Ok(v);
                }
                let maker = &info["snap"]["publisher"];
                let by = text(maker, "display-name");
                let sure = matches!(text(maker, "validation"), "verified" | "starred");
                let mut l = vec![
                    if classic {
                        fact(
                            false,
                            "No box around it",
                            "It is a classic snap, so it can do everything you can do",
                        )
                    } else {
                        fact(
                            true,
                            "Runs in its own box",
                            "Snap keeps it apart from your system and your other apps",
                        )
                    },
                    fact(true, "Downloads are signed", "Snap checks the store's signature"),
                ];
                if !by.is_empty() {
                    l.insert(
                        1,
                        if sure {
                            fact(true, "The Snap Store checked the maker", by)
                        } else {
                            fact(false, "The maker isn't checked", "Anyone can publish in the Snap Store")
                        },
                    );
                }
                v = reach::page(
                    v,
                    l,
                    vec![
                        ("Maker".into(), by.into()),
                        ("Published on".into(), "Snap Store".into()),
                        ("License".into(), text(&info["snap"], "license").replace("unset", "")),
                        ("Page".into(), text(&info["snap"], "store-url").into()),
                    ],
                );
                v
            }
            "web" => {
                let u = web::check(id)?;
                let l = vec![
                    fact(
                        true,
                        "Stays inside the browser",
                        "It can do what the website can do in a browser, and nothing else",
                    ),
                    if u.starts_with("https://") {
                        fact(true, "The connection is encrypted", "Others on your network can't read it")
                    } else {
                        fact(false, "The connection isn't encrypted", "Others on your network could read it")
                    },
                ];
                reach::page(
                    json!({ "box": "browser", "perms": Value::Null }),
                    l,
                    vec![("Website".into(), web::host(&u).into())],
                )
            }
            "docker" => reach::page(
                json!({ "box": "container", "perms": Value::Null }),
                vec![
                    fact(true, "Runs in a container", "It only sees the folders and ports you give it"),
                    fact(false, "Anyone can publish there", "Look for official images or a maker you know"),
                ],
                maker("Maker"),
            ),
            _ => {
                let admin = source(src).is_ok_and(|s| s.admin());
                let v = reach::free(admin);
                if !full {
                    return Ok(v);
                }
                let mut l = vec![fact(
                    false,
                    "No box around it",
                    "Like most programs, it can do everything you can do",
                )];
                let mut from = maker("Maker");
                match src {
                    "fluid" => {
                        l.push(fact(
                            true,
                            "Signed by its maker",
                            "FluidStore checks Lin8x's signature before it installs anything",
                        ));
                        l.push(fact(true, "Open source", "Anyone can read the code"));
                        from = vec![
                            ("Maker".into(), "Lin8x".into()),
                            (
                                "Source code".into(),
                                fluid::get(id)
                                    .map_or(String::new(), |f| format!("https://github.com/{}", f.repo)),
                            ),
                        ];
                    }
                    "link" => {
                        l.push(fact(
                            true,
                            "The download is checked",
                            "FluidStore compares it with the fingerprint its project or GitHub lists",
                        ));
                        l.push(fact(
                            false,
                            "Nobody else looked at it",
                            "It comes straight from the project, without a store in between",
                        ));
                        from = vec![
                            ("Maker".into(), id.split('/').next().unwrap_or("").into()),
                            (
                                "Source code".into(),
                                github::repo(id).map_or(String::new(), |r| format!("https://github.com/{r}")),
                            ),
                        ];
                    }
                    "apt" | "dnf" | "zypper" | "pacman" | "apk" => {
                        l.push(fact(
                            true,
                            "Packages are signed",
                            format!("{name} checks the signature of the place they come from"),
                        ));
                        l.push(fact(
                            false,
                            "Installs as administrator",
                            "Its install steps run with full rights",
                        ));
                    }
                    "winget" | "scoop" | "choco" => l.push(fact(
                        true,
                        "The download is checked",
                        format!("{name} compares it with the fingerprint in its catalog"),
                    )),
                    "npm" | "pipx" | "cargo" => l.push(fact(
                        false,
                        "Anyone can publish there",
                        format!("Nobody at {name} looks at an app before it appears"),
                    )),
                    "kde" | "gnome" => l.push(fact(
                        false,
                        "Runs as part of your desktop",
                        "An add-on can see and change what your desktop does",
                    )),
                    _ => {}
                }
                reach::page(v, l, from)
            }
        })
    }

    fn reach_android(
        &self,
        src: &str,
        id: &str,
        have: Option<phone::Installed>,
        sdk: u32,
        full: bool,
    ) -> Value {
        let apks = if full || have.is_none() { self.apks() } else { Default::default() };
        let a = apks.iter().find(|a| a.id == id && fdroid::source(&a.repo) == src);
        let asks =
            have.as_ref().map(|h| h.asks.clone()).or(a.filter(|a| a.target > 0).map(|a| a.asks.clone()));
        let v = asks
            .map_or(json!({ "box": "android", "perms": Value::Null }), |l| reach::android(&l, have.as_ref()));
        if !full {
            return v;
        }
        let repos = self.repos();
        let repo = a.and_then(|a| repos.iter().find(|r| r.id == a.repo)).map_or("", |r| r.name.as_str());
        let (l, mut from) = reach::android_facts(a, have.as_ref(), repo, sdk);
        if let Some(h) = &have {
            from.insert(0, ("Installed by".into(), phone::origin(h).into()));
        }
        reach::page(v, l, from)
    }

    /// The short answer for many apps at once, in the same order. Nothing where it can't be told.
    fn reach_all(&self, a: &Value) -> Value {
        let l: Vec<Value> = a["apps"].as_array().into_iter().flatten().take(600).cloned().collect();
        let (next, out) = (std::sync::atomic::AtomicUsize::new(0), Mutex::new(vec![Value::Null; l.len()]));
        std::thread::scope(|t| {
            for _ in 0..AT_ONCE.min(l.len()) {
                t.spawn(|| {
                    while let Some((i, mut x)) =
                        Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, l.get(i)?.clone())))
                    {
                        x["here"] = json!(true);
                        if let Ok(v) = self.reach(&x, false) {
                            out.lock().unwrap()[i] = v;
                        }
                    }
                });
            }
        });
        json!(out.into_inner().unwrap())
    }

    fn androids(&self) -> Vec<Package> {
        if !android::ready(&*self.runner) {
            return vec![];
        }
        android::here(&Menu::read(&self.dirs), &self.apks(), &self.store.get("links"))
    }

    fn android(&self, a: &Value, tell: &mut dyn FnMut(Progress), stop: &AtomicBool) -> Result<Value, Error> {
        let (id, dir) =
            (text(a, "id"), self.cache.clone().unwrap_or_else(|| std::env::temp_dir().join("fluidstore")));
        let note = |new: Option<Value>| {
            let _ = self.store.change("links", |l| {
                if let Some(l) = l.as_array_mut() {
                    l.retain(|x| x["android"] != id);
                    l.extend(new);
                }
            });
        };
        match text(a, "action") {
            "setup" => self.runner.change(&android::setup(), tell, stop)?,
            "play" => {
                let _ = android::close(&*self.runner);
                self.runner.change(&android::play_setup(), tell, stop)?
            }
            "number" => {
                return android::play_number(&*self.runner, tell, stop).map(|n| json!({ "number": n }))
            }
            "refresh" => {
                // Every catalog shows its apps as soon as it is read, not only when the last one is.
                let (repos, mut trouble) = (self.repos(), None);
                let place = |a: &fdroid::Apk| repos.iter().position(|r| r.id == a.repo);
                for r in repos.iter().filter(|r| r.on) {
                    match fdroid::refresh(&*self.runner, &dir, std::slice::from_ref(r), tell, stop) {
                        Ok(true) => {
                            let mut l: Vec<_> =
                                self.apks().iter().filter(|a| a.repo != r.id).cloned().collect();
                            l.extend(fdroid::load(&dir, std::slice::from_ref(r)));
                            l.sort_by_key(place);
                            *self.apks.lock().unwrap() = Some(Arc::new(l));
                        }
                        Ok(false) => {}
                        Err(Error::Stopped) => return Err(Error::Stopped),
                        Err(e) => trouble = Some(e),
                    }
                }
                if let Some(e) = trouble.filter(|_| self.apks().is_empty()) {
                    return Err(e);
                }
            }
            "install" | "update" => {
                let l = self.apks();
                let from = text(a, "source");
                let app =
                    l.iter().find(|x| x.id == id && fdroid::source(&x.repo) == from).ok_or_else(|| {
                        Error::Failed("This app isn't in the Android catalogs any more.".into())
                    })?;
                if let Some(p) = &self.phone {
                    self.hand_over(p.as_ref(), app, &dir, tell, stop)?;
                    return Ok(json!({ "version": app.version }));
                }
                let n = android::install(&*self.runner, app, &dir, tell, stop)?;
                note(Some(n));
                return Ok(json!({ "version": app.version }));
            }
            "remove" if self.phone.is_some() => self.phone()?.remove(crate::source::check_id(id)?, stop)?,
            "remove" => {
                android::remove(&*self.runner, id, tell, stop)?;
                note(None);
            }
            _ => return Err(Error::Unsupported),
        }
        Ok(Value::Null)
    }

    fn phone(&self) -> Result<&dyn phone::Phone, Error> {
        self.phone.as_deref().ok_or(Error::Unsupported)
    }

    /// Downloads an app from a catalog, checks it, and lets Android install it.
    fn hand_over(
        &self,
        p: &dyn phone::Phone,
        a: &fdroid::Apk,
        dir: &std::path::Path,
        tell: &mut dyn FnMut(Progress),
        stop: &AtomicBool,
    ) -> Result<(), Error> {
        std::fs::create_dir_all(dir).map_err(|e| Error::Failed(e.to_string()))?;
        let file = dir.join(format!("{}.apk", a.id));
        let done = self.runner.download(&a.file, &file, tell, stop).and_then(|got| {
            if got != a.sha256 {
                return Err(Error::Failed(
                    "The download doesn't match what the catalog says, so it was thrown away.".into(),
                ));
            }
            tell(Progress { percent: Some(100), step: ASKS.into(), ..Default::default() });
            p.install(&file, stop)
        });
        let _ = std::fs::remove_file(&file);
        done.map(|_| ())
    }

    /// Installs, updates or removes a Fluid app or one from a link on a phone.
    fn release_on_phone(
        &self,
        a: &Value,
        tell: &mut dyn FnMut(Progress),
        stop: &AtomicBool,
    ) -> Result<Value, Error> {
        let (p, src, id) = (self.phone()?, text(a, "source"), text(a, "id"));
        let app =
            if src == "fluid" { Some(fluid::get(id).ok_or_else(|| Error::BadId(id.into()))?) } else { None };
        let repo = match app {
            Some(f) => f.repo.to_string(),
            None => github::repo(id).ok_or_else(|| Error::BadId(id.into()))?,
        };
        if text(a, "action") == "remove" {
            return p.remove(&self.package_name(src, id)?, stop).map(|_| Value::Null);
        }
        let dir = self.cache.clone().unwrap_or_else(std::env::temp_dir);
        let slug: String = app.map_or_else(|| repo.to_lowercase().replace('/', "-"), |f| f.id.into());
        let (file, version) = github::fetch_apk(
            &*self.runner,
            &github::Install {
                id: &slug,
                name: app.map_or("", |f| f.name),
                summary: "",
                repo: &repo,
                key: app.and_then(|f| f.key),
                replace: None,
                icon: None,
                version: exact(a).then_some(text(a, "version")),
            },
            &dir,
            tell,
            stop,
        )?;
        tell(Progress { percent: Some(100), step: ASKS.into(), ..Default::default() });
        let done = p.install(&file, stop);
        let _ = std::fs::remove_file(&file);
        let pkg = done?;
        if src == "link" {
            let _ = self.store.change("links", |l| {
                if let Some(l) = l.as_array_mut() {
                    l.retain(|x| x["pkg"] != pkg.as_str());
                    l.push(json!({ "repo": repo, "pkg": pkg }));
                }
            });
        }
        if app.is_some_and(|f| fluid::later_package(f.id).is_some_and(|p| p != pkg)) {
            // The name was a guess until now.
            let _ = self.store.change("own", |l| {
                let mine = l.as_array_mut().into_iter().flatten().filter(|x| x["repo"] == repo.as_str());
                mine.for_each(|x| x["pkg"] = pkg.as_str().into());
            });
            fluid::learn(&self.store.get("own"));
        }
        Ok(json!({ "version": version }))
    }

    /// What Android calls an app that FluidStore knows by another id.
    fn package_name(&self, src: &str, id: &str) -> Result<String, Error> {
        let missing = || Error::Missing(id.into());
        match src {
            "fluid" => phone::fluid(id).map(String::from).ok_or_else(missing),
            "link" => {
                let l = self.store.get("links");
                let x = l.as_array().and_then(|l| l.iter().find(|x| x["repo"] == id && x["pkg"].is_string()));
                x.map(|x| text(x, "pkg").to_string()).ok_or_else(missing)
            }
            _ => crate::source::check_id(id).map(String::from),
        }
    }

    /// Package managers refuse to remove something that is held, and Chocolatey doesn't even say so.
    fn let_go(&self, a: &Value, tell: &mut dyn FnMut(Progress), stop: &AtomicBool) -> Result<(), Error> {
        let (s, id) = (source(text(a, "source"))?, text(a, "id"));
        if text(a, "action") != "remove" || !s.can().contains(&Can::Hold) {
            return Ok(());
        }
        let held = self.read(s, &Query::Held).unwrap_or_default();
        if held.iter().any(|h| h.id.split(':').next() == id.split(':').next()) {
            self.runner.change(&s.act(&Action::Hold { id: id.into(), on: false })?, tell, stop)?;
        }
        Ok(())
    }

    /// The web apps on this phone, each under the address FluidStore knows it by.
    fn sites(&self) -> Result<phone::Sites, Error> {
        Ok(phone::tidy(self.phone()?.sites()?, &self.store.get("links")))
    }

    /// The browser that installed a web app which only it knows about. Empty for all others.
    fn full(&self, id: &str) -> String {
        let l = self.store.get("links");
        let x = l.as_array().and_then(|l| l.iter().find(|x| x["web"] == id));
        x.map_or(String::new(), |x| text(x, "full").to_string())
    }

    /// How a web app that is on this phone opens: in which browser, and whether that browser installed it.
    fn way(&self, id: &str) -> Value {
        let by = self.full(id);
        let l = self.sites().unwrap_or_default().apps;
        match l.iter().find(|x| x.url == id) {
            Some(x) => json!({ "full": x.full, "browser": x.browser }),
            None if !by.is_empty() => json!({ "full": true, "browser": by }),
            None => Value::Null,
        }
    }

    /// The browser web apps open in, if there is one.
    fn browser(&self) -> Option<String> {
        match &self.phone {
            Some(p) => p.sites().ok().map(|s| s.browser).filter(|b| !b.is_empty()),
            None => web::browser().map(|b| b.0.to_string()),
        }
    }

    fn website(&self, a: &Value, tell: &mut dyn FnMut(Progress), stop: &AtomicBool) -> Result<Value, Error> {
        let id = web::check(text(a, "id"))?;
        let known = web::sites().iter().find(|s| s.url == id).map_or("", |s| &s.name);
        // Someone who only typed the address gets the site's own name.
        let name = Some(text(a, "name")).filter(|n| !n.is_empty() && !n.contains("://")).unwrap_or(known);
        let clean = web::clean_name(name, &id);
        let (mut pinned, mut left, mut kept) = (false, false, false);
        match (text(a, "action"), &self.phone) {
            (what @ ("install" | "update"), Some(p)) => {
                let b = web::png(&*self.runner, &id, text(a, "icon"));
                let b = b.map(|b| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b));
                let icon = b.map_or(String::new(), |b| format!("data:image/png;base64,{b}"));
                tell(Progress { percent: Some(100), step: ASKS.into(), ..Default::default() });
                // An update keeps the browser that the app was made for.
                let own = self.sites()?.apps.into_iter().find(|x| x.url == id && !x.full).map(|x| x.browser);
                let browser = own.filter(|_| what == "update").unwrap_or_else(|| text(a, "browser").into());
                match p.make(&id, &clean, &icon, &browser, stop) {
                    // The icon from before has nothing left to do.
                    Ok(()) => left = p.unpin(&id).unwrap_or(false),
                    Err(Error::Failed(why)) if what == "install" => {
                        log::note(&format!("web {id}: only an icon, because {why}"));
                        (pinned, kept) = (p.sites()?.icons, true);
                        if pinned {
                            p.pin(&id, &clean, &icon, stop)?;
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
            ("remove", Some(p)) => {
                let apps = self.sites()?.apps;
                let mut l = apps.iter().filter(|x| x.url == id).peekable();
                left = l.peek().is_none() && !self.full(&id).is_empty();
                for app in l {
                    p.remove(&app.id, stop)?;
                }
                left |= p.unpin(&id)?;
            }
            ("install", _) => web::add(&*self.runner, &id, name, text(a, "icon"))?,
            ("remove", _) => web::remove(&Menu::read(&self.dirs), &id, name)?,
            _ => return Err(Error::Unsupported),
        }
        // Icons on Windows and Android can't say which site they belong to, so that is written down.
        let _ = self.store.change("links", |l| {
            if let Some(l) = l.as_array_mut().filter(|_| cfg!(windows) || self.phone.is_some()) {
                l.retain(|x| x["web"] != id.as_str());
                // Android itself knows the ones that are apps.
                if text(a, "action") == "install" && (self.phone.is_none() || kept) {
                    l.push(json!({ "web": id, "name": clean, "pinned": pinned, "kept": kept }));
                }
            }
        });
        // `left` says that a gray icon stays on the home screen.
        Ok(if left { json!({ "left": true }) } else { Value::Null })
    }

    /// Installs, updates or removes an app that comes straight from its releases.
    fn release(&self, a: &Value, tell: &mut dyn FnMut(Progress), stop: &AtomicBool) -> Result<Value, Error> {
        if self.phone.is_some() {
            return self.release_on_phone(a, tell, stop);
        }
        let (src, id) = (text(a, "source"), text(a, "id"));
        let menu = Menu::read(&self.dirs);
        let (app, repo) = match src {
            "fluid" => {
                let f = fluid::get(id).ok_or_else(|| Error::BadId(id.into()))?;
                (Some(f), f.repo.to_string())
            }
            _ => (None, github::repo(id).ok_or_else(|| Error::BadId(id.into()))?),
        };
        let entry = match app {
            Some(f) => fluid::here(f, &menu).and_then(|h| h.entry),
            None => menu.entries.iter().find(|e| e.repo == repo).cloned(),
        };
        if text(a, "action") == "remove" {
            if cfg!(windows) {
                let name = app.map_or(text(a, "name"), |f| f.name).to_lowercase();
                let u = fluid::installed_windows()
                    .into_iter()
                    .find(|w| w.0.to_lowercase().starts_with(&name))
                    .map(|w| w.2)
                    .filter(|u| !u.is_empty());
                uninstall_windows(&u.ok_or_else(|| Error::Missing(id.into()))?)?;
            } else {
                github::remove(&*self.runner, &entry.ok_or_else(|| Error::Missing(id.into()))?)?;
            }
            if src == "link" {
                let _ = self
                    .store
                    .change("links", |l| l.as_array_mut().map(|l| l.retain(|x| x["repo"] != repo.as_str())));
            }
            return Ok(Value::Null);
        }
        if entry.is_some() && entry.as_ref().and_then(github::appimage).is_none() {
            return Err(Error::Failed(
                "This copy came from a package, so it updates itself or through your system.".into(),
            ));
        }
        let name =
            app.map_or_else(|| repo.split('/').nth(1).unwrap_or(&repo).to_string(), |f| f.name.to_string());
        let slug: String = app.map_or_else(|| repo.to_lowercase().replace('/', "-"), |f| f.id.into());
        let icon = text(a, "icon");
        let v = github::install(
            &*self.runner,
            &github::Install {
                id: &slug,
                name: &name,
                summary: app.map_or("", |f| f.summary),
                repo: &repo,
                key: app.and_then(|f| f.key),
                replace: entry.as_ref().and_then(github::appimage),
                icon: Some(icon)
                    .filter(|i| i.starts_with("<svg") && i.len() < 200_000 && !i.contains("<script")),
                version: exact(a).then_some(text(a, "version")),
            },
            tell,
            stop,
        )?;
        if src == "link" {
            let _ = self.store.change("links", |l| {
                if let Some(l) = l.as_array_mut() {
                    l.retain(|x| x["repo"] != repo.as_str());
                    l.push(json!({ "repo": repo, "name": name }));
                }
            });
        }
        if text(a, "action") == "install" {
            self.stay(&format!("{src}:{id}"), exact(a));
        }
        Ok(json!({ "version": v }))
    }

    fn open(&self, a: &Value) -> Result<Value, Error> {
        let (src, id, name) = (text(a, "source"), text(a, "id"), text(a, "name"));
        if let Some(p) = &self.phone {
            if src == "web" {
                let (id, by) = (web::check(id)?, self.full(id));
                let apps = self.sites()?.apps;
                return match apps.iter().find(|x| x.url == id) {
                    Some(x) if x.full => p.open(&x.id),
                    None if !by.is_empty() => p.visit(&id, &by),
                    _ => p.site(&id, name),
                }
                .map(|_| Value::Null);
            }
            return p.open(&self.package_name(src, id)?).map(|_| Value::Null);
        }
        if cfg!(windows) {
            return fluid::open_windows(fluid::get(id).map_or(name, |f| f.name)).map(|_| Value::Null);
        }
        if fdroid::is(src) {
            return android::open(&*self.runner, id).map(|_| Value::Null);
        }
        let menu = Menu::read(&self.dirs);
        let e = match src {
            "fluid" => fluid::get(id).and_then(|f| fluid::here(f, &menu)).and_then(|h| h.entry),
            "link" => menu.entries.iter().find(|e| e.repo == id).cloned(),
            "web" => menu.entries.iter().find(|e| e.web == id).cloned(),
            _ => menu.entry_of(src, id, &*self.runner).cloned(),
        };
        let e = e.ok_or_else(|| {
            Error::Failed(format!("{} has nothing to open.", if name.is_empty() { id } else { name }))
        })?;
        if e.terminal && !self.runner.has("x-terminal-emulator") && !self.runner.has("konsole") {
            return Err(Error::Failed(format!(
                "{} runs in a terminal. Open one and type {}.",
                e.name, e.exec[0]
            )));
        }
        if e.terminal {
            let t = if self.runner.has("konsole") { "konsole" } else { "x-terminal-emulator" };
            let l: Vec<String> =
                [t, "-e"].iter().map(|x| x.to_string()).chain(e.exec.iter().cloned()).collect();
            return desktop::start(&l).map(|_| Value::Null);
        }
        desktop::start(&e.exec).map(|_| Value::Null)
    }
}

/// Letters and digits as they are, everything else as %XX.
fn encoded(q: &str) -> String {
    let b = q.bytes().take(200);
    b.map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The command line program's name in a release.
fn cli_file() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "fluidstore-cli-linux-x86_64",
        ("linux", "aarch64") => "fluidstore-cli-linux-aarch64",
        ("windows", _) => "fluidstore-cli-windows-x64.exe",
        _ => return None,
    })
}

fn key(p: &Package) -> String {
    format!("{}:{}", p.source, p.id)
}

/// The caller wants this version and no other.
fn exact(a: &Value) -> bool {
    a["exact"] == true && !text(a, "version").is_empty()
}

/// Sources FluidStore takes care of itself, without a package manager.
fn own_source(s: &str) -> bool {
    ["fluid", "link", "web", "kde", "gnome"].contains(&s) || fdroid::is(s)
}

fn uninstall_windows(cmd: &str) -> Result<(), Error> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // The command comes from Windows' own list and is already quoted the way its program wants.
        let ok = std::process::Command::new("cmd")
            .raw_arg(format!("/c \"{cmd}\""))
            .creation_flags(0x0800_0000)
            .status()
            .map_err(|e| Error::Failed(e.to_string()))?
            .success();
        if ok {
            Ok(())
        } else {
            Err(Error::Failed("The uninstaller was closed or stopped before it finished.".into()))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
        Err(Error::Unsupported)
    }
}

/// A catalog file: {"name", "by", "apps": [{"source", "id", "name", …}]}.
pub fn read_catalog(t: &str) -> Result<Value, Error> {
    let bad = || Error::Failed("That isn't a FluidStore catalog.".into());
    let v: Value = serde_json::from_str(t).map_err(|_| bad())?;
    let known = |s: &str| own_source(s) || sources::get(s).is_some();
    let apps: Vec<Package> = v["apps"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .take(2000)
        .filter_map(|x| serde_json::from_value::<Package>(x.clone()).ok())
        .filter(|p| {
            known(&p.source)
                && if p.source == "web" {
                    web::check(&p.id).is_ok()
                } else {
                    crate::source::check_id(&p.id).is_ok()
                }
        })
        .map(|p| Package {
            exact: p.exact && crate::source::check_version(&p.version).is_ok(),
            build: if flatpak::build_ok(&p.build) { p.build } else { String::new() },
            size: String::new(),
            version: if p.exact && crate::source::check_version(&p.version).is_ok() {
                p.version
            } else {
                String::new()
            },
            new_version: String::new(),
            opens: false,
            held: false,
            icon: if p.icon.starts_with("https://dl.flathub.org/") { p.icon } else { String::new() },
            ..p
        })
        .collect();
    let cut = |k: &str| text(&v, k).chars().take(80).collect::<String>();
    if apps.is_empty() || cut("name").trim().is_empty() {
        return Err(bad());
    }
    Ok(json!({ "name": cut("name"), "by": cut("by"), "keep": v["keep"] == true, "apps": apps }))
}

/// What a source mostly holds, when it doesn't say more about a package.
fn what(source: &str) -> &'static str {
    match source {
        "flatpak" | "snap" | "winget" | "choco" | "scoop" => "app",
        "cargo" | "npm" | "pipx" | "brew" => "cli",
        "docker" => "container",
        "fwupd" => "firmware",
        _ => "package",
    }
}

fn source(id: &str) -> Result<&'static dyn Source, Error> {
    sources::get(id).ok_or_else(|| Error::Failed("There is no such source.".into()))
}

fn text<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Tell;
    use std::path::Path;

    type Answers = Vec<(&'static str, Result<&'static str, Error>)>;
    /// Answers from a list and remembers changes, without starting anything or going online.
    struct Fake(Answers, Arc<Mutex<Vec<Plan>>>);
    impl Fake {
        fn find(&self, line: &str) -> Result<String, Error> {
            let hit = self.0.iter().filter(|x| line.starts_with(x.0)).max_by_key(|x| x.0.len());
            hit.map(|x| x.1.clone().map(String::from)).unwrap_or(Err(Error::Offline))
        }
    }
    impl Runner for Fake {
        fn has(&self, p: &str) -> bool {
            self.0.iter().any(|x| x.0.split(' ').next() == Some(p))
        }
        fn read(&self, p: &Plan, _: Duration) -> Result<String, Error> {
            self.find(&format!("{} {}", p.program, p.args.join(" ")))
        }
        fn change(&self, p: &Plan, tell: Tell, _: &AtomicBool) -> Result<(), Error> {
            tell(Progress { percent: Some(50), step: "Working".into(), ..Default::default() });
            self.1.lock().unwrap().push(p.clone());
            Ok(())
        }
        fn start(&self, p: &Plan) -> Result<(), Error> {
            self.1.lock().unwrap().push(p.clone());
            Ok(())
        }
        fn fetch(&self, url: &str, _: Option<&str>) -> Result<String, Error> {
            self.find(url)
        }
        fn download(&self, url: &str, to: &Path, _: Tell, _: &AtomicBool) -> Result<String, Error> {
            let t = self.find(url)?;
            std::fs::write(to, &t).unwrap();
            use sha2::Digest;
            Ok(sha2::Sha256::digest(t).iter().map(|b| format!("{b:02x}")).collect())
        }
    }
    fn app(l: Answers) -> (App, Arc<Mutex<Vec<Plan>>>) {
        let log = Arc::new(Mutex::new(vec![]));
        (App::with(Box::new(Fake(l, log.clone())), vec![], None), log)
    }

    #[test]
    fn joins_a_search_and_reports_the_source_that_failed() {
        let (a, _) = app(vec![
            ("flatpak search", Ok("org.example.Pigment\tPigment\t4.3\tflathub\tPaint\n")),
            ("snap find", Ok("Name     Version  Publisher  Notes  Summary\npigment  4.2      atelier    -      Paint\n")),
            ("cargo search", Err(Error::Failed("no index".into()))),
        ]);
        let v = a.call("search", &json!({ "q": "pigment" })).unwrap();
        assert_eq!(v["results"].as_array().unwrap().len(), 1, "{v}");
        assert_eq!(v["results"][0]["from"].as_array().unwrap().len(), 2);
        assert_eq!(v["problems"][0]["source"], "cargo");
        let v = a.call("search", &json!({ "q": "pigment", "only": ["snap"] })).unwrap();
        assert_eq!(
            (v["results"][0]["from"][0]["source"].as_str(), v["problems"].as_array().unwrap().len()),
            (Some("snap"), 0)
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn the_catalog_gives_packages_their_icon_and_type() {
        let (a, _) = app(vec![
            (
                "https://flathub.org/api/v2/search",
                Ok(
                    r#"{"hits":[{"app_id":"org.example.Pigment","name":"Pigment","summary":"Paint","type":"desktop-application","icon":"https://dl.flathub.org/p.png"}]}"#,
                ),
            ),
            ("apt-get", Ok("")),
            ("apt-cache search", Ok("pigment - paint things\nlibpig - a library\n")),
            ("npm search", Ok(r#"[{"name":"pigment","version":"9","description":"not it"}]"#)),
        ]);
        let v = a.call("search", &json!({ "q": "pigment" })).unwrap();
        let r = v["results"].as_array().unwrap();
        let apt = r.iter().find(|x| x["from"][0]["source"] == "apt" && x["name"] == "Pigment").unwrap();
        assert_eq!(
            (apt["type"].as_str(), apt["icon"].as_str()),
            (Some("app"), Some("https://dl.flathub.org/p.png"))
        );
        // Without Flatpak on the device, the catalog only describes; it isn't offered as a source.
        assert_eq!(apt["from"].as_array().unwrap().len(), 1);
        let npm = r.iter().find(|x| x["from"][0]["source"] == "npm").unwrap();
        assert_eq!((npm["type"].as_str(), npm["icon"].as_str()), (Some("cli"), Some("")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_added_remote_is_searched_and_shown() {
        let (a, _) = app(vec![
            ("https://flathub.org/api/v2/search", Ok(r#"{"hits":[{"app_id":"org.example.Pigment","name":"Pigment","type":"desktop-application"}]}"#)),
            ("flatpak remotes", Ok("flathub\tFlathub\thttps://dl.flathub.org/repo/\tsystem\nnightly\tNightly\thttps://example.org/repo/\tuser\n")),
            ("flatpak search", Ok("org.example.Pigment\tPigment\t4\tflathub\tPaint\norg.example.Dawn\tDawn\t1\tnightly\tNew\n")),
            ("flatpak remote-ls --app", Ok("org.example.Dawn\tDawn\t1\tnightly\tNew\n")),
        ]);
        let v = a.call("search", &json!({ "q": "a" })).unwrap();
        let l: Vec<&str> = v["results"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["from"][0]["source"] == "flatpak")
            .map(|r| text(r, "name"))
            .collect();
        assert!(l.contains(&"Dawn") && l.contains(&"Pigment"), "{l:?}");
        let f = a.call("feed", &json!({ "only": ["flatpak"] })).unwrap();
        assert_eq!(
            (f[0]["title"].as_str(), f[0]["apps"][0]["from"][0]["origin"].as_str()),
            (Some("nightly"), Some("nightly"))
        );
        assert!(a.call("feed", &json!({ "only": ["snap"] })).unwrap().as_array().unwrap().is_empty());
    }

    #[test]
    fn updates_say_what_you_have_now_and_skip_held_ones() {
        let (a, _) = app(vec![
            (
                "flatpak remote-ls",
                Ok("org.example.Pigment\tPigment\t4.3\tflathub\norg.example.Held\tHeld\t2\tflathub\n"),
            ),
            ("flatpak list", Ok("org.example.Pigment\tPigment\t4.2\tflathub\n")),
            ("flatpak mask", Ok("Masked patterns:\n  org.example.Held\n")),
        ]);
        let v = a.call("updates", &json!({})).unwrap();
        assert_eq!(v["packages"].as_array().unwrap().len(), 1);
        assert_eq!(
            (v["packages"][0]["version"].as_str(), v["packages"][0]["new_version"].as_str()),
            (Some("4.2"), Some("4.3"))
        );
    }

    #[test]
    fn plan_shows_and_job_does() {
        let (a, log) = app(vec![("snap", Ok(""))]);
        let args =
            json!({ "job": "1", "source": "snap", "action": "install", "id": "pigment", "name": "Pigment" });
        assert_eq!(a.call("plan", &args).unwrap()["args"], json!(["install", "pigment"]));
        assert!(log.lock().unwrap().is_empty());
        let mut seen = vec![];
        a.job(&args, &mut |p| seen.push(p)).unwrap();
        assert_eq!((log.lock().unwrap().len(), seen[0].percent), (1, Some(50)));
        assert_eq!(a.call("load", &json!({})).unwrap()["history"][0]["name"], "Pigment");
        for bad in [
            json!({ "source": "snap", "action": "install", "id": "--dangerous" }),
            json!({ "source": "nope", "action": "install", "id": "x" }),
            json!({ "source": "snap", "action": "explode", "id": "x" }),
        ] {
            assert!(a.job(&bad, &mut |_| {}).is_err());
        }
        assert_eq!(log.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_held_app_is_let_go_before_it_is_removed() {
        let (a, log) = app(vec![("snap list", Ok("Name Version Rev Tracking Publisher Notes\npigment 4 1 latest/stable x held\nother 1 1 latest/stable x -\n"))]);
        for id in ["pigment", "other"] {
            a.job(&json!({ "source": "snap", "action": "remove", "id": id }), &mut |_| {}).unwrap();
        }
        let l: Vec<String> = log.lock().unwrap().iter().map(|p| p.args.join(" ")).collect();
        assert_eq!(l, ["refresh --unhold pigment", "remove pigment", "remove other"]);
    }

    #[test]
    fn exact_versions_stay_and_one_password_covers_several() {
        let (a, log) = app(vec![
            ("apt-get", Ok("")),
            ("snap", Ok("")),
            ("flatpak", Ok("")),
            ("snap list", Ok("")),
            ("apt-mark", Ok("")),
        ]);
        let go = |v: Value| a.job(&v, &mut |_| {});
        go(json!({ "source": "apt", "action": "install", "id": "pigment", "version": "1.2-3", "exact": true })).unwrap();
        go(json!({ "source": "flatpak", "action": "install", "id": "org.example.P", "origin": "flathub", "version": "4", "exact": true, "build": "ab".repeat(32) })).unwrap();
        assert!(go(
            json!({ "source": "apt", "action": "install", "id": "pigment", "version": "--x", "exact": true })
        )
        .is_err());
        assert!(go(
            json!({ "source": "snap", "action": "install", "id": "pigment", "version": "1", "exact": true })
        )
        .is_err());
        go(json!({ "source": "apt", "action": "update", "id": "a", "ids": ["a", "b", "c"] })).unwrap();
        assert!(go(json!({ "source": "apt", "action": "update", "id": "a", "ids": ["--x"] })).is_err());
        assert!(log.lock().unwrap().last().unwrap().args.ends_with(&["a".into(), "b".into(), "c".into()]));
        go(json!({ "source": "system", "action": "update-all", "with": ["apt", "snap", "flatpak", "x; rm"] })).unwrap();
        let l = log.lock().unwrap();
        assert_eq!(l[0].args.last().unwrap(), "pigment=1.2-3");
        assert_eq!((l[1].args[0].as_str(), l[1].admin), ("hold", true));
        assert!(l[3].args.iter().any(|x| x.starts_with("--commit=abab")) && l[4].args[0] == "mask");
        let all = l.last().unwrap();
        assert!(all.admin && all.args[1].contains("'snap' 'refresh'") && all.args[1].contains("'upgrade'"));
        assert!(!all.args[1].contains("flatpak") && !all.args[1].contains("rm"));
    }

    /// A phone that writes down what it is asked to do.
    struct Pocket(Arc<Mutex<Vec<String>>>, bool, u64);
    impl phone::Phone for Pocket {
        fn sdk(&self) -> u32 {
            34
        }
        fn list(&self) -> Result<Vec<phone::Installed>, Error> {
            Ok(vec![phone::Installed {
                id: "io.github.lin8x.fluidmusic".into(),
                name: "FluidMusic".into(),
                version: "0.1".into(),
                opens: true,
                ..Default::default()
            }])
        }
        fn allowed(&self) -> bool {
            true
        }
        fn allow(&self) -> Result<bool, Error> {
            Ok(true)
        }
        fn install(&self, f: &Path, stop: &AtomicBool) -> Result<String, Error> {
            // Android doesn't answer until someone stops it.
            while self.1 && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            if self.1 {
                return Err(Error::Stopped);
            }
            assert_eq!(std::fs::read_to_string(f).unwrap(), "data");
            self.0.lock().unwrap().push("install".into());
            Ok("org.example.lantern".into())
        }
        fn remove(&self, id: &str, _: &AtomicBool) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("remove {id}"));
            Ok(())
        }
        fn open(&self, id: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("open {id}"));
            Ok(())
        }
        fn page(&self, id: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("page {id}"));
            Ok(())
        }
        fn sites(&self) -> Result<phone::Sites, Error> {
            let l = self.0.lock().unwrap();
            let pinned = l.iter().filter_map(|x| x.strip_prefix("pin ").map(String::from)).collect();
            let site = |u: &str| phone::Site {
                id: "web.a".into(),
                url: u.into(),
                name: "Example".into(),
                number: self.2,
                browser: "org.example.browser".into(),
                full: false,
            };
            let gone = l.iter().any(|x| x == "remove web.a");
            let mut apps: Vec<_> =
                l.iter().filter_map(|x| x.strip_prefix("make ").filter(|_| !gone).map(site)).collect();
            if l.iter().any(|x| x == "chrome made one")
                && !l.iter().any(|x| x == "remove org.chromium.webapk.b")
            {
                let url = "https://www.instagram.com/?utm_source=pwa_homescreen".into();
                apps.push(phone::Site { id: "org.chromium.webapk.b".into(), url, full: true, ..site("") });
            }
            let browsers =
                vec![phone::Browser { id: "app.vanadium.browser".into(), name: "Vanadium".into() }];
            Ok(phone::Sites { browser: "Vanadium".into(), browsers, apps, pinned, icons: true })
        }
        fn visit(&self, u: &str, browser: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("visit {u} in {browser}"));
            Ok(())
        }
        fn make(&self, u: &str, _: &str, _: &str, browser: &str, _: &AtomicBool) -> Result<(), Error> {
            let mut l = self.0.lock().unwrap();
            if !browser.is_empty() {
                l.push(format!("for {browser}"));
            }
            if l.iter().any(|x| x == "refuse") {
                return Err(Error::Failed("Blocked".into()));
            }
            l.push(format!("make {u}"));
            Ok(())
        }
        fn pin(&self, u: &str, name: &str, icon: &str, _: &AtomicBool) -> Result<(), Error> {
            assert!(name == "Example" && icon.is_empty(), "a drawing isn't a picture Android takes");
            self.0.lock().unwrap().push(format!("pin {u}"));
            Ok(())
        }
        fn unpin(&self, u: &str) -> Result<bool, Error> {
            self.0.lock().unwrap().retain(|x| x != &format!("pin {u}"));
            Ok(true)
        }
        fn site(&self, u: &str, name: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("site {u} {name}"));
            Ok(())
        }
        fn view(&self, u: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(u.into());
            Ok(())
        }
    }

    #[test]
    fn a_web_app_on_a_phone_is_an_app_of_its_own() {
        let log = Arc::new(Mutex::new(vec![]));
        let a = app(vec![]).0.on(Box::new(Pocket(log.clone(), false, phone::SITE)));
        let w = |what: &str| json!({ "source": "web", "action": what, "id": "https://example.org/", "name": "Example" });
        let count = |what: &str| {
            let l = a.call(what, &json!({ "only": [] })).unwrap();
            l["packages"].as_array().unwrap().iter().filter(|p| p["source"] == "web").count()
        };
        // Where Android refuses, there is an icon, and it isn't offered again and again.
        log.lock().unwrap().push("refuse".into());
        a.job(&w("install"), &mut |_| {}).unwrap();
        assert_eq!((count("installed"), count("updates")), (1, 0));
        // One from an older version can become an app. Its icon goes gray, and it is listed once.
        a.store.change("links", |l| l[0].as_object_mut().unwrap().remove("kept")).unwrap();
        assert_eq!((count("installed"), count("updates")), (1, 1));
        assert!(a.job(&w("update"), &mut |_| {}).is_err(), "it stays as it was, and says why");
        assert_eq!(count("updates"), 1);
        log.lock().unwrap().retain(|x| x != "refuse");
        assert_eq!(a.job(&w("update"), &mut |_| {}).unwrap()["left"], true);
        assert_eq!((count("installed"), count("updates")), (1, 0));
        assert_eq!(*log.lock().unwrap(), ["make https://example.org/"]);
        a.job(&w("remove"), &mut |_| {}).unwrap();
        assert_eq!(count("installed"), 0);
        assert_eq!(log.lock().unwrap().last().unwrap(), "remove web.a");
        // One from an older FluidStore is offered the newest make of it.
        let old = Arc::new(Mutex::new(vec!["make https://example.org/".to_string()]));
        let a = app(vec![]).0.on(Box::new(Pocket(old, false, phone::SITE - 1)));
        let l = a.call("updates", &json!({ "only": [] })).unwrap();
        assert_eq!(
            (&l["packages"][0]["version"], &l["packages"][0]["new_version"]),
            (&json!("1"), &json!("2"))
        );
        // What only works on a computer isn't offered on a phone.
        let has = |a: &App| a.call("web", &json!({})).unwrap().to_string().contains("web.whatsapp.com");
        assert!(!has(&a) && has(&app(vec![]).0));
    }

    #[test]
    fn a_browser_on_a_phone_can_install_web_apps() {
        let log = Arc::new(Mutex::new(vec![]));
        let a = app(vec![]).0.on(Box::new(Pocket(log.clone(), false, phone::SITE)));
        let insta = "https://www.instagram.com/";
        let w = |what: &str, u: &str| json!({ "source": "web", "action": what, "id": u, "name": "Example" });
        let last = || log.lock().unwrap().last().unwrap().clone();
        let here = || -> Vec<String> {
            let l = a.call("installed", &json!({ "only": [] })).unwrap();
            let l = l["packages"].as_array().unwrap().iter().filter(|p| p["source"] == "web");
            l.map(|p| text(p, "id").to_string()).collect()
        };
        assert_eq!(a.call("about", &json!({})).unwrap()["browsers"][0]["id"], "app.vanadium.browser");
        a.call("web_visit", &json!({ "id": insta, "browser": "org.chrome" })).unwrap();
        assert_eq!(last(), format!("visit {insta} in org.chrome"));
        assert!(here().is_empty(), "nothing is installed yet");
        // Chrome makes a real app, which is found by itself, under the address FluidStore knows.
        log.lock().unwrap().push("chrome made one".into());
        assert_eq!(here(), [insta]);
        a.call("web_added", &json!({ "id": insta, "browser": "org.chrome", "name": "Instagram" })).unwrap();
        assert_eq!(here(), [insta], "it is listed once");
        assert!(a.call("updates", &json!({ "only": [] })).unwrap()["packages"]
            .as_array()
            .unwrap()
            .is_empty());
        a.call("open", &w("open", insta)).unwrap();
        assert_eq!(last(), "open org.chromium.webapk.b");
        assert!(a.job(&w("remove", insta), &mut |_| {}).is_ok() && here().is_empty());
        // Another browser only makes an icon. It opens there, and only the person can take the icon away.
        let u = "https://example.org/";
        a.call("web_added", &json!({ "id": u, "browser": "org.fox", "name": "Example" })).unwrap();
        assert_eq!(here(), [u]);
        a.call("open", &w("open", u)).unwrap();
        assert_eq!(last(), format!("visit {u} in org.fox"));
        let way = |u: &str| a.call("details", &json!({ "source": "web", "id": u })).unwrap()["way"].clone();
        assert_eq!((way(u), way(insta)), (json!({ "full": true, "browser": "org.fox" }), Value::Null));
        assert_eq!(a.job(&w("remove", u), &mut |_| {}).unwrap()["left"], true);
        assert!(here().is_empty());
        // The simple way takes a browser too, and an update keeps it whatever is chosen by then.
        let mut j = w("install", u);
        j["browser"] = json!("org.fox");
        a.job(&j, &mut |_| {}).unwrap();
        assert!(log.lock().unwrap().contains(&"for org.fox".to_string()));
        assert_eq!(way(u), json!({ "full": false, "browser": "org.example.browser" }));
        j["action"] = json!("update");
        a.job(&j, &mut |_| {}).unwrap();
        assert!(log.lock().unwrap().contains(&"for org.example.browser".to_string()));
    }

    #[test]
    fn works_on_a_phone() {
        let ok = "3a6eb0790f39ac87c94f3856b2dd2c5d110e6811602261a9a923d3bb23adc8b7"; // "data"
        let rel: &'static str = format!(r#"{{"tag_name":"v2.0","assets":[{{"name":"Lantern.apk","browser_download_url":"https://x/a","size":4,"digest":"sha256:{ok}"}}]}}"#).leak();
        let log = Arc::new(Mutex::new(vec![]));
        let a = app(vec![("https://api.github.com/repos/", Ok(rel)), ("https://x/", Ok("data"))])
            .0
            .on(Box::new(Pocket(log.clone(), false, phone::SITE)));
        let f = a.call("fluid", &json!({ "check": true })).unwrap();
        assert_eq!(
            (f[0]["installed"].as_bool(), f[0]["update"].as_bool(), f[1]["installed"].as_bool()),
            (Some(true), Some(true), Some(false))
        );
        let l = json!({ "source": "link", "action": "install", "id": "someone/lantern" });
        assert_eq!(a.job(&l, &mut |_| {}).unwrap()["version"], "2.0");
        assert!(
            a.job(&json!({ "source": "fluid", "action": "install", "id": "fluidmusic" }), &mut |_| {})
                .is_err(),
            "a Fluid app without a signature is refused"
        );
        a.call("open", &json!({ "source": "fluid", "id": "fluidmusic" })).unwrap();
        a.job(&json!({ "source": "link", "action": "remove", "id": "someone/lantern" }), &mut |_| {})
            .unwrap();
        a.call("play_open", &json!({ "q": "a b&c" })).unwrap();
        // A web app gets an icon, is listed while the icon is there, and goes when it is dragged away.
        assert_eq!(a.call("about", &json!({})).unwrap()["browser"], "Vanadium");
        let w = |what: &str| json!({ "source": "web", "action": what, "id": "https://example.org/", "name": "Example", "icon": "<svg/>" });
        let web = || {
            let l = a.call("installed", &json!({})).unwrap();
            l["packages"].as_array().unwrap().iter().filter(|p| p["source"] == "web").count()
        };
        // Nothing starts while FluidStore restarts, and it doesn't restart while something runs.
        assert!(a.leave() && a.job(&w("install"), &mut |_| {}).is_err());
        a.remain();
        let mut free = true;
        a.job(&w("install"), &mut |_| free &= a.leave()).unwrap();
        assert!(a.leave());
        a.remain();
        assert_eq!(web(), 1);
        a.call("open", &w("")).unwrap();
        let mut held = std::mem::take(&mut *log.lock().unwrap());
        assert_eq!(held.pop().as_deref(), Some("site https://example.org/ Example"));
        assert_eq!(web(), 0, "without its icon it isn't there");
        *log.lock().unwrap() = held;
        assert_eq!(a.job(&w("remove"), &mut |_| {}).unwrap()["left"], true);
        assert_eq!(web(), 0);
        assert_eq!(
            *log.lock().unwrap(),
            [
                "install",
                "open io.github.lin8x.fluidmusic",
                "remove org.example.lantern",
                "market://search?c=apps&q=a%20b%26c",
                "make https://example.org/",
                "remove web.a"
            ]
        );
    }

    #[test]
    fn a_question_without_an_answer_can_be_stopped() {
        let ok = "3a6eb0790f39ac87c94f3856b2dd2c5d110e6811602261a9a923d3bb23adc8b7"; // "data"
        let rel: &'static str = format!(r#"{{"tag_name":"v2.0","assets":[{{"name":"Lantern.apk","browser_download_url":"https://x/a","size":4,"digest":"sha256:{ok}"}}]}}"#).leak();
        let a = app(vec![("https://api.github.com/repos/", Ok(rel)), ("https://x/", Ok("data"))])
            .0
            .on(Box::new(Pocket(Default::default(), true, phone::SITE)));
        let job = |n: &str| json!({ "job": n, "source": "link", "action": "install", "id": format!("someone/{n}") });
        std::thread::scope(|t| {
            let first = t.spawn(|| a.job(&job("one"), &mut |_| {}));
            std::thread::sleep(std::time::Duration::from_millis(80));
            let next = t.spawn(|| a.job(&job("two"), &mut |_| {}));
            std::thread::sleep(std::time::Duration::from_millis(80));
            // The one that waits for its turn stops at once, and so does the one Android never answers.
            for (n, j) in [("two", next), ("one", first)] {
                a.call("stop", &json!({ "job": n })).unwrap();
                assert!(matches!(j.join().unwrap(), Err(Error::Stopped)), "{n}");
            }
        });
    }

    #[test]
    fn no_answer_is_not_the_same_as_no_file() {
        let a = app(vec![("https://api.github.com/repos/", Err(Error::Failed("status 403".into())))]).0;
        for check in [false, true] {
            let f = a.call("fluid", &json!({ "check": check })).unwrap();
            assert!(f.as_array().unwrap().iter().all(|x| x["known"] == false && x["can"] == false));
        }
        let a = app(vec![("https://api.github.com/repos/", Err(Error::Failed("status 404".into())))]).0;
        let f = a.call("fluid", &json!({ "check": true })).unwrap();
        assert!(f.as_array().unwrap().iter().all(|x| x["known"] == true));
    }

    #[test]
    fn icons_only_come_from_the_stores() {
        let dir = std::env::temp_dir().join(format!("fs-pic-{}", std::process::id()));
        let mut a = app(vec![("https://f-droid.org/repo/", Ok("<svg xmlns='x'/>"))]).0;
        a.cache = Some(dir.clone());
        let get = |u: &str| a.call("picture", &json!({ "url": u }));
        let v = get("https://f-droid.org/repo/a/icon.png").unwrap();
        assert!(v.as_str().unwrap().starts_with("data:image/svg+xml;base64,"));
        for bad in ["https://evil.example/x.png", "https://f-droid.org/repo/../x", "file:///etc/passwd"] {
            assert!(get(bad).is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_github_token_is_checked_and_never_told() {
        let (a, _) = app(vec![("https://api.github.com/user", Ok(r#"{"login":"sam"}"#))]);
        let t = "ghp_".to_string() + &"a".repeat(36);
        let v = a.call("github", &json!({ "do": "token", "token": t })).unwrap();
        assert!(v["name"] == "sam" && !v.to_string().contains("ghp_"));
        assert!(a.call("github", &json!({ "do": "token", "token": "hello there" })).is_err());
    }

    #[test]
    fn reads_shared_catalogs_carefully() {
        let v = read_catalog(r#"{"name":"Class","by":"Sam","apps":[{"source":"snap","id":"pigment","name":"P","icon":"https://evil.example/x"},{"source":"snap","id":"--x","name":"bad"},{"source":"what","id":"x","name":"bad"}]}"#).unwrap();
        assert_eq!((v["apps"].as_array().unwrap().len(), v["apps"][0]["icon"].is_null()), (1, true));
        for bad in ["", "[]", r#"{"name":"x","apps":[]}"#, "<html>"] {
            assert!(read_catalog(bad).is_err());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn installs_updates_and_checks_a_release() {
        // Every path lives in a folder of its own, given to the engine through the environment.
        let t = std::env::temp_dir().join(format!("fs-app-{}", std::process::id()));
        std::fs::create_dir_all(t.join("home")).unwrap();
        std::env::set_var("HOME", t.join("home"));
        std::env::set_var("XDG_DATA_HOME", t.join("data"));
        let ok = "3a6eb0790f39ac87c94f3856b2dd2c5d110e6811602261a9a923d3bb23adc8b7"; // "data"
        let rel = |v: &str, h: &str| -> &'static str {
            format!(r#"{{"tag_name":"v{v}","assets":[{{"name":"Lantern-x86_64.AppImage","browser_download_url":"https://x/{v}","size":4,"digest":"sha256:{h}"}},{{"name":"Lantern-aarch64.AppImage","browser_download_url":"https://x/{v}","size":4,"digest":"sha256:{h}"}}]}}"#).leak()
        };
        let mk = |v: &str, h: &str| {
            App::with(
                Box::new(Fake(
                    vec![
                        ("https://api.github.com/repos/someone/lantern/", Ok(rel(v, h))),
                        ("https://x/", Ok("data")),
                    ],
                    Default::default(),
                )),
                vec![t.join("data")],
                None,
            )
        };
        let args = json!({ "source": "link", "action": "install", "id": "someone/lantern" });
        let bad = mk("1.0", "00").job(&args, &mut |_| {});
        assert!(matches!(bad, Err(Error::Failed(m)) if m.contains("thrown away")));
        let a = mk("1.0", ok);
        assert_eq!(a.job(&args, &mut |_| {}).unwrap()["version"], "1.0");
        let file = t.join("home/Applications/someone-lantern.appimage");
        assert!(file.is_file());
        assert_eq!(
            std::fs::read_dir(t.join("home/Applications")).unwrap().count(),
            1,
            "nothing half done is left"
        );
        assert_eq!(a.call("installed", &json!({})).unwrap()["packages"][0]["version"], "1.0");
        let b = mk("1.1", ok);
        assert_eq!(b.call("updates", &json!({})).unwrap()["packages"][0]["new_version"], "1.1");
        b.job(&json!({ "source": "link", "action": "update", "id": "someone/lantern" }), &mut |_| {})
            .unwrap();
        assert!(b.call("updates", &json!({})).unwrap()["packages"].as_array().unwrap().is_empty());
        b.job(&json!({ "source": "link", "action": "remove", "id": "someone/lantern" }), &mut |_| {})
            .unwrap();
        assert!(
            !file.exists()
                && b.call("installed", &json!({})).unwrap()["packages"].as_array().unwrap().is_empty()
        );
        // A web app needs a browser, so this part only runs where there is one.
        if web::browser().is_some() {
            let w = json!({ "source": "web", "action": "install", "id": "https://example.org/", "name": "Example", "icon": "<svg xmlns='http://www.w3.org/2000/svg'/>" });
            b.job(&w, &mut |_| {}).unwrap();
            let p = b.call("installed", &json!({})).unwrap()["packages"][0].clone();
            assert_eq!(
                (p["name"].as_str(), p["type"].as_str(), p["opens"].as_bool()),
                (Some("Example"), Some("web"), Some(true))
            );
            b.job(&json!({ "source": "web", "action": "remove", "id": "https://example.org/", "name": "Example" }), &mut |_| {}).unwrap();
            assert!(b.call("installed", &json!({})).unwrap()["packages"].as_array().unwrap().is_empty());
        }
        std::fs::remove_dir_all(t).unwrap();
    }
}
