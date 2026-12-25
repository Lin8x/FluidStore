//! The one door into the engine: `App::call` takes a JSON command and returns JSON.
use crate::run::{Runner, System};
use crate::source::{Action, Can, Error, Package, Plan, Query, Source};
use crate::{assets, fluid, merge, sources, version};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

pub struct App {
    runner: Box<dyn Runner>,
    entry_dirs: Vec<std::path::PathBuf>,
}

impl Default for App {
    fn default() -> Self {
        App { runner: Box::new(System), entry_dirs: fluid::entry_dirs() }
    }
}

const WAIT: Duration = Duration::from_secs(90);
/// How many sources are asked at once.
const AT_ONCE: usize = 8;

impl App {
    pub fn new(runner: Box<dyn Runner>, entry_dirs: Vec<std::path::PathBuf>) -> Self {
        App { runner, entry_dirs }
    }

    /// Commands: sources, installed, updates, search {q}, fluid, plan and run {source, action, id, origin, purge},
    /// open {id}. `only` limits any of the first four to some sources.
    pub fn call(&self, cmd: &str, a: &Value) -> Result<Value, Error> {
        match cmd {
            "sources" => Ok(self.sources()),
            "installed" => Ok(self.ask(Query::Installed, a)),
            "updates" => Ok(self.ask(Query::Updates, a)),
            "search" => {
                let q = text(a, "q");
                let mut v = self.ask(Query::Search(q.into()), a);
                let l: Vec<Package> = serde_json::from_value(v["packages"].take()).unwrap_or_default();
                let mut m = merge::merge(l);
                merge::rank(&mut m, q);
                Ok(json!({ "results": m, "problems": v["problems"] }))
            }
            "fluid" => Ok(self.fluid(a["check"].as_bool().unwrap_or(true))),
            "plan" => Ok(json!(self.plan(a)?)),
            "run" => {
                let p = self.plan(a)?;
                self.runner.change(&p)?;
                Ok(json!({ "ok": true, "plan": p }))
            }
            "open" => self.open(text(a, "id")),
            _ => Err(Error::Failed(format!("There is no command called {cmd}."))),
        }
    }

    fn ready(&self) -> impl Iterator<Item = &'static dyn Source> + '_ {
        sources::all().filter(|s| self.runner.has(s.program()))
    }

    fn sources(&self) -> Value {
        json!(sources::all()
            .map(|s| json!({ "id": s.id(), "name": s.name(), "kind": s.kind(), "program": s.program(), "ready": self.runner.has(s.program()), "can": s.can() }))
            .collect::<Vec<_>>())
    }

    /// Asks every source that can answer, a few at a time. One that fails never hides the others.
    fn ask(&self, q: Query, a: &Value) -> Value {
        let need = match q {
            Query::Installed => Can::List,
            Query::Updates => Can::Updates,
            Query::Search(_) => Can::Search,
        };
        let only: Option<Vec<&str>> =
            a["only"].as_array().map(|l| l.iter().filter_map(Value::as_str).collect());
        let list: Vec<_> = self
            .ready()
            .filter(|s| s.can().contains(&need) && only.as_ref().is_none_or(|o| o.contains(&s.id())))
            .collect();
        let (mut packages, mut problems) = (vec![], vec![]);
        for group in list.chunks(AT_ONCE) {
            let done: Vec<_> = std::thread::scope(|t| {
                let h: Vec<_> = group
                    .iter()
                    .map(|s| {
                        let q = &q;
                        t.spawn(move || self.read(*s, q))
                    })
                    .collect();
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
        json!({ "packages": packages, "problems": problems })
    }

    fn read(&self, s: &dyn Source, q: &Query) -> Result<Vec<Package>, Error> {
        let get =
            |q: &Query| s.query(q).and_then(|p| self.runner.read(&p, WAIT)).and_then(|o| s.parse(q, &o));
        let mut l = get(q)?;
        // Some tools list updates without the version you have now, so look that up.
        if *q == Query::Updates && l.iter().any(|p| p.version.is_empty()) {
            let have: HashMap<String, String> =
                get(&Query::Installed).unwrap_or_default().into_iter().map(|p| (p.id, p.version)).collect();
            for p in l.iter_mut().filter(|p| p.version.is_empty()) {
                p.version = have.get(&p.id).cloned().unwrap_or_default();
            }
        }
        Ok(l)
    }

    fn plan(&self, a: &Value) -> Result<Plan, Error> {
        let id = text(a, "id").to_string();
        let s = sources::get(text(a, "source"))
            .ok_or_else(|| Error::Failed("There is no such source.".into()))?;
        s.act(&match text(a, "action") {
            "install" => Action::Install { id, origin: text(a, "origin").into() },
            "update" => Action::Update { id },
            "update-all" => Action::UpdateAll,
            "remove" => Action::Remove { id, purge: a["purge"].as_bool().unwrap_or(false) },
            _ => return Err(Error::Unsupported),
        })
    }

    /// The Fluid apps with what is installed, what is new, and the file that fits this device.
    fn fluid(&self, check: bool) -> Value {
        let here = fluid::entries(&self.entry_dirs);
        let latest: Vec<Option<Result<fluid::Release, Error>>> = if !check {
            fluid::APPS.iter().map(|_| None).collect()
        } else {
            std::thread::scope(|t| {
                let h: Vec<_> = fluid::APPS
                    .iter()
                    .map(|a| {
                        t.spawn(move || {
                            self.runner.read(&fluid::latest(a), WAIT).and_then(|o| fluid::read_release(&o))
                        })
                    })
                    .collect();
                h.into_iter()
                    .map(|h| {
                        Some(h.join().unwrap_or(Err(Error::Failed("The check stopped unexpectedly.".into()))))
                    })
                    .collect()
            })
        };
        let l = fluid::APPS.iter().zip(latest).map(|(a, r)| {
            let e = here.iter().find(|e| e.app == a.id);
            let (new, file, why) = match r {
                Some(Ok(r)) => (r.version.clone(), assets::pick(&r.files, assets::Os::here(), assets::Arch::here(), None).cloned(), None),
                Some(Err(e)) => (String::new(), None, Some(e.to_string())),
                None => (String::new(), None, None),
            };
            let mut old = e.map(|e| e.version.clone()).unwrap_or_default();
            let mut update = !old.is_empty() && !new.is_empty() && version::newer(&new, &old);
            // Many launcher entries don't say their version. An AppImage exactly as big as the
            // newest one is the newest one; any other size means an update is waiting.
            if let (true, Some(have), Some(f)) = (old.is_empty(), e.and_then(fluid::Entry::appimage_size), &file) {
                if have == f.size {
                    old = new.clone();
                } else {
                    update = f.name.to_lowercase().ends_with(".appimage");
                }
            }
            json!({ "app": fluid::package(a, &old, &new), "installed": e.is_some(), "update": update, "file": file, "problem": why })
        });
        json!(l.collect::<Vec<_>>())
    }

    fn open(&self, id: &str) -> Result<Value, Error> {
        let e = fluid::entries(&self.entry_dirs)
            .into_iter()
            .find(|e| e.app == id)
            .ok_or_else(|| Error::Missing(id.into()))?;
        let mut child = std::process::Command::new(&e.exec[0])
            .args(&e.exec[1..])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|x| Error::Failed(x.to_string()))?;
        std::thread::spawn(move || child.wait());
        Ok(json!({ "ok": true }))
    }
}

fn text<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// Answers from a list and remembers changes, without starting anything.
    struct Fake(Vec<(&'static str, Result<&'static str, Error>)>, Arc<Mutex<Vec<Plan>>>);
    impl Runner for Fake {
        fn has(&self, p: &str) -> bool {
            self.0.iter().any(|x| x.0.split(' ').next() == Some(p))
        }
        fn read(&self, p: &Plan, _: Duration) -> Result<String, Error> {
            let line = format!("{} {}", p.program, p.args.join(" "));
            let hit = self.0.iter().filter(|x| line.starts_with(x.0)).max_by_key(|x| x.0.len());
            hit.map(|x| x.1.clone().map(String::from))
                .unwrap_or_else(|| Err(Error::Failed(format!("no answer for {line}"))))
        }
        fn change(&self, p: &Plan) -> Result<(), Error> {
            self.1.lock().unwrap().push(p.clone());
            Ok(())
        }
    }
    fn app(l: Vec<(&'static str, Result<&'static str, Error>)>) -> (App, Arc<Mutex<Vec<Plan>>>) {
        let log = Arc::new(Mutex::new(vec![]));
        (App::new(Box::new(Fake(l, log.clone())), vec![]), log)
    }

    #[test]
    fn joins_a_search_and_reports_the_source_that_failed() {
        let (a, _) = app(vec![
            ("flatpak search", Ok("org.example.Pigment\tPigment\t4.3\tflathub\tPaint\n")),
            ("snap find", Ok("Name     Version  Publisher  Notes  Summary\npigment  4.2      atelier    -      Paint\n")),
            ("cargo search", Err(Error::Failed("offline".into()))),
        ]);
        let v = a.call("search", &json!({ "q": "pigment" })).unwrap();
        assert_eq!(v["results"].as_array().unwrap().len(), 1);
        assert_eq!(v["results"][0]["from"].as_array().unwrap().len(), 2);
        assert_eq!(v["problems"][0]["source"], "cargo");
        let v = a.call("search", &json!({ "q": "pigment", "only": ["snap"] })).unwrap();
        assert_eq!(
            (v["results"][0]["from"][0]["source"].as_str(), v["problems"].as_array().unwrap().len()),
            (Some("snap"), 0)
        );
    }

    #[test]
    fn updates_say_what_you_have_now() {
        let (a, _) = app(vec![
            ("flatpak remote-ls", Ok("org.example.Pigment\tPigment\t4.3\tflathub\n")),
            ("flatpak list", Ok("org.example.Pigment\tPigment\t4.2\tflathub\n")),
        ]);
        let v = a.call("updates", &json!({})).unwrap();
        assert_eq!(
            (v["packages"][0]["version"].as_str(), v["packages"][0]["new_version"].as_str()),
            (Some("4.2"), Some("4.3"))
        );
    }

    #[test]
    fn plan_shows_and_run_does() {
        let (a, log) = app(vec![("snap", Ok(""))]);
        let args = json!({ "source": "snap", "action": "install", "id": "pigment" });
        assert_eq!(a.call("plan", &args).unwrap()["args"], json!(["install", "pigment"]));
        assert!(log.lock().unwrap().is_empty());
        a.call("run", &args).unwrap();
        assert_eq!(log.lock().unwrap().len(), 1);
        for bad in [
            json!({ "source": "snap", "action": "install", "id": "--dangerous" }),
            json!({ "source": "nope", "action": "install", "id": "x" }),
            json!({ "source": "snap", "action": "explode", "id": "x" }),
        ] {
            assert!(a.call("run", &bad).is_err());
        }
        assert_eq!(log.lock().unwrap().len(), 1);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn fluid_apps_know_their_updates() {
        let dir = std::env::temp_dir().join(format!("fluidstore-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("a.desktop"),
            "[Desktop Entry]\nName=FluidMusic\nExec=/x\nX-AppImage-Version=0.26.0\n",
        )
        .unwrap();
        std::fs::write(dir.join("b.desktop"), "[Desktop Entry]\nName=FluidLink\nExec=/x\n").unwrap();
        let f = Fake(
            vec![(
                "curl",
                Ok(
                    r#"{"tag_name":"v0.27.0","assets":[{"name":"App-Linux-x86_64.AppImage","browser_download_url":"u","size":8},{"name":"App-Linux-aarch64.AppImage","browser_download_url":"u","size":8}]}"#,
                ),
            )],
            Default::default(),
        );
        let (img, same) = (dir.join("old.AppImage"), dir.join("same.AppImage"));
        std::fs::write(&img, "1234").unwrap();
        std::fs::write(&same, "12345678").unwrap();
        for (n, p) in [("FluidGallery", &img), ("FluidFiles", &same)] {
            std::fs::write(
                dir.join(format!("{n}.desktop")),
                format!("[Desktop Entry]\nName={n}\nExec={}\n", p.display()),
            )
            .unwrap();
        }
        let v = App::new(Box::new(f), vec![dir.clone()]).call("fluid", &json!({})).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        let get = |id: &str| v.as_array().unwrap().iter().find(|x| x["app"]["id"] == id).unwrap().clone();
        assert_eq!(
            (get("fluidmusic")["installed"].clone(), get("fluidmusic")["update"].clone()),
            (json!(true), json!(true))
        );
        assert_eq!(
            (get("fluidlink")["installed"].clone(), get("fluidlink")["update"].clone()),
            (json!(true), json!(false))
        );
        assert_eq!(get("fluidcamera")["installed"], json!(false));
        assert_eq!(get("fluidgallery")["update"], json!(true));
        assert_eq!(
            (get("fluidfiles")["update"].clone(), get("fluidfiles")["app"]["version"].clone()),
            (json!(false), json!("0.27.0"))
        );
    }
}
