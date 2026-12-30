//! Finding apps on GitHub: by words, or everything one person makes. GitHub can't search for the files
//! in a release, so each project's newest release is looked at on GitHub's own pages, which aren't counted.
use crate::assets::{self, Arch, Os};
use crate::github;
use crate::polite;
use crate::run::Runner;
use crate::source::Error;
use serde_json::{json, Value};

/// How many projects of one person are looked at, the last changed ones first.
const MOST: usize = 60;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Project {
    pub repo: String,
    pub name: String,
    pub about: String,
    pub icon: String,
    pub license: String,
    /// When something was last sent to it, as GitHub writes it.
    pub pushed: String,
}

/// A name GitHub allows, with or without an @ or the address in front.
pub fn user(text: &str) -> Option<&str> {
    let t = text.trim().trim_start_matches("https://").trim_start_matches("www.");
    let t = t.strip_prefix("github.com/").unwrap_or(t).trim_start_matches('@').trim_end_matches('/');
    let ok = !t.is_empty()
        && t.len() < 40
        && !t.starts_with('-')
        && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(t)
}

/// Projects in one of GitHub's answers. Copies of other people's projects don't count, and private ones
/// are never shown, also when someone is signed in and could see them.
fn read(l: &Value) -> Vec<Project> {
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    let l = l.as_array().into_iter().flatten();
    l.filter(|x| x["private"] == false && x["fork"] != true)
        .filter_map(|x| {
            Some(Project {
                repo: github::repo(x["full_name"].as_str()?)?,
                name: t(&x["name"]),
                about: t(&x["description"]).chars().take(200).collect(),
                icon: t(&x["owner"]["avatar_url"]),
                license: t(&x["license"]["spdx_id"]).replace("NOASSERTION", ""),
                pushed: t(&x["pushed_at"]),
            })
        })
        .collect()
}

fn ask(r: &dyn Runner, path: &str) -> Result<Value, Error> {
    let t = r.fetch(&format!("https://api.github.com/{path}"), None)?;
    serde_json::from_str(&t).map_err(|e| Error::Unreadable(e.to_string()))
}

/// Everything public that one person or group has.
pub fn of(r: &dyn Runner, name: &str) -> Result<Vec<Project>, Error> {
    let name = user(name).ok_or_else(|| Error::Failed("That isn't a name GitHub allows.".into()))?;
    let v = ask(r, &format!("users/{name}/repos?per_page=100&sort=pushed&type=owner"));
    let v = v.map_err(|e| match e {
        Error::Failed(m) if m.contains("404") => Error::Failed(format!("Nobody on GitHub is called {name}.")),
        e => e,
    })?;
    let mut l = read(&v);
    l.truncate(MOST);
    Ok(l)
}

/// Projects that match some words. For a phone, the ones that say they are for Android come first.
pub fn find(r: &dyn Runner, words: &str, os: Os) -> Result<Vec<Project>, Error> {
    let ways: &[(&str, u32)] =
        if os == Os::Android { &[(" topic:android", 15), (" android", 15), ("", 10)] } else { &[("", 30)] };
    let (mut out, mut why): (Vec<Project>, _) = (vec![], None);
    for (more, n) in ways {
        let q = encoded(&format!("{}{more}", words.trim()));
        match ask(r, &format!("search/repositories?per_page={n}&q={q}")) {
            Ok(v) => {
                for p in read(&v["items"]) {
                    if !out.iter().any(|o| o.repo == p.repo) {
                        out.push(p);
                    }
                }
            }
            Err(e) => why = Some(e),
        }
    }
    match why {
        Some(e) if out.is_empty() => Err(e),
        _ => Ok(out),
    }
}

fn encoded(q: &str) -> String {
    let one = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    };
    q.bytes().map(one).collect()
}

/// Whether FluidStore can install this file on that system.
pub fn fits(name: &str, os: Os) -> bool {
    let n = name.to_lowercase();
    match os {
        Os::Android => n.ends_with(".apk"),
        Os::Windows => n.ends_with(".exe") || n.ends_with(".msi"),
        Os::Linux => n.ends_with(".appimage"),
    }
}

/// The newest version of each project, when it has a file for one of these systems. The outer `None` means
/// GitHub didn't answer, which says nothing about the project.
pub fn look(r: &dyn Runner, l: &[Project], on: &[Os]) -> Vec<Option<Option<String>>> {
    let one = |p: &Project| {
        github::glance(r, &p.repo).map(|x| {
            x.filter(|x| {
                on.iter().any(|os| {
                    assets::pick(&x.files, *os, Arch::here(), None).is_some_and(|f| fits(&f.name, *os))
                })
            })
            .map(|x| x.version)
        })
    };
    std::thread::scope(|t| {
        let h: Vec<_> = l.iter().map(|p| t.spawn(move || one(p))).collect();
        h.into_iter().map(|h| h.join().unwrap_or(None)).collect()
    })
}

/// The apps of the person behind FluidStore that aren't in the built-in list, so a new one shows up on its
/// own. `old` is the answer from last time: only projects that changed since then are looked at again.
pub fn own(r: &dyn Runner, old: &Value) -> Result<Value, Error> {
    let mut l = of(r, crate::fluid::MAKER)?;
    l.retain(|p| !crate::fluid::built_in(&p.repo));
    let before = |p: &Project| old.as_array()?.iter().find(|x| x["repo"] == p.repo.as_str());
    // A release can get its files up to a day after the last change, so a fresh "no" isn't final.
    let same = |p: &Project| {
        before(p).filter(|x| {
            let at = polite::seconds(&p.pushed).unwrap_or(u64::MAX - 86_400);
            x["pushed"] == p.pushed.as_str() && x["at"].as_u64().is_some_and(|t| t > at + 86_400)
        })
    };
    let new: Vec<Project> = l.iter().filter(|p| same(p).is_none()).cloned().collect();
    let found = look(r, &new, &[Os::Android, Os::Linux, Os::Windows]);
    let entry = |p: &Project| {
        let i = new.iter().position(|n| n == p);
        let Some(app) = i.and_then(|i| found[i].as_ref()) else { return before(p).cloned() };
        let mut v = json!({ "repo": p.repo, "name": p.name, "about": p.about, "pushed": p.pushed, "at": polite::now(), "app": app.is_some() });
        if let Some(pkg) = before(p).and_then(|x| x["pkg"].as_str()) {
            v["pkg"] = pkg.into();
        }
        Some(v)
    };
    Ok(json!(l.iter().filter_map(entry).collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Progress, Tell};
    use crate::source::Plan;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// A made-up GitHub: "lantern" has an app for phones, "notes" has no release, "gone" doesn't answer.
    #[derive(Default)]
    struct Hub(AtomicUsize);
    impl Runner for Hub {
        fn has(&self, _: &str) -> bool {
            false
        }
        fn read(&self, _: &Plan, _: std::time::Duration) -> Result<String, Error> {
            Err(Error::Unsupported)
        }
        fn change(&self, _: &Plan, _: Tell, _: &AtomicBool) -> Result<(), Error> {
            Err(Error::Unsupported)
        }
        fn start(&self, _: &Plan) -> Result<(), Error> {
            Err(Error::Unsupported)
        }
        fn download(
            &self,
            _: &str,
            _: &Path,
            _: &mut dyn FnMut(Progress),
            _: &AtomicBool,
        ) -> Result<String, Error> {
            Err(Error::Unsupported)
        }
        fn fetch(&self, url: &str, _: Option<&str>) -> Result<String, Error> {
            let p = |n: &str, private: bool, fork: bool| json!({ "full_name": format!("Lin8x/{n}"), "name": n, "description": "Made up", "private": private, "fork": fork, "owner": { "avatar_url": "https://avatars.githubusercontent.com/u/1?v=4" }, "license": { "spdx_id": "MIT" }, "pushed_at": "2020-01-01T00:00:00Z" });
            let l = json!([
                p("lantern", false, false),
                p("secret", true, false),
                p("copy", false, true),
                p("notes", false, false),
                p("gone", false, false),
                p("FluidMusic", false, false)
            ]);
            if url.contains("/users/Nobody/") {
                return Err(Error::Failed("404".into()));
            }
            if url.contains("/users/") {
                return Ok(l.to_string());
            }
            if url.contains("/search/") {
                return if url.contains("topic%3Aandroid") {
                    Ok(json!({ "items": l }).to_string())
                } else {
                    Err(Error::Offline)
                };
            }
            // An upload from before GitHub kept hashes.
            Ok("<a href=\"/Lin8x/lantern/releases/download/v2/lantern.apk\">".into())
        }
        fn leads_to(&self, url: &str) -> Option<String> {
            self.0.fetch_add(1, Ordering::Relaxed);
            match url {
                u if u.contains("/gone/") => None,
                u if u.contains("/lantern/") => {
                    Some("https://github.com/Lin8x/lantern/releases/tag/v2".into())
                }
                u => Some(u.replace("/latest", "")),
            }
        }
    }

    #[test]
    fn finds_projects_with_a_file_that_fits() {
        let r = Hub::default();
        let l = find(&r, "night light", Os::Android).unwrap();
        let names: Vec<&str> = l.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["lantern", "notes", "gone", "FluidMusic"], "nothing private and no copies");
        assert_eq!((l[0].license.as_str(), l[0].about.as_str()), ("MIT", "Made up"));
        assert_eq!(look(&r, &l[..3], &[Os::Android]), [Some(Some("2".to_string())), Some(None), None]);
        assert_eq!(look(&r, &l[..1], &[Os::Linux]), [Some(None)], "an app for phones only");
        assert!(find(&r, "x", Os::Linux).is_err());
        assert!(of(&r, "Nobody").unwrap_err().to_string().contains("Nobody"));
    }

    #[test]
    fn new_apps_of_the_maker_show_up_on_their_own() {
        let r = Hub::default();
        let l = own(&r, &json!([])).unwrap();
        let of = |v: &Value| {
            v.as_array()
                .unwrap()
                .iter()
                .map(|x| format!("{} {}", x["repo"].as_str().unwrap(), x["app"]))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            of(&l),
            ["Lin8x/lantern true", "Lin8x/notes false"],
            "no answer is not remembered as a no"
        );
        assert_eq!(r.0.load(Ordering::Relaxed), 3);
        assert_eq!(of(&own(&r, &l).unwrap()), of(&l));
        assert_eq!(r.0.load(Ordering::Relaxed), 4, "only what isn't known is looked at again");
    }

    #[test]
    fn knows_a_github_name() {
        for t in ["Lin8x", "@Lin8x", " github.com/Lin8x/ ", "https://github.com/Lin8x"] {
            assert_eq!(user(t), Some("Lin8x"), "{t}");
        }
        for t in ["", "a b", "a/b", "-x", "../x", "a?b"] {
            assert_eq!(user(t), None, "{t}");
        }
    }
}
