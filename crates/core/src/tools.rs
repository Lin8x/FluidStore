//! Well-known command line tools, with the name each package manager has for them. Package managers
//! only know "a package", so this is what makes the Command line page possible.
use crate::source::Package;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Item {
    pub name: String,
    pub cmd: String,
    pub cat: String,
    pub summary: String,
    pub from: BTreeMap<String, String>,
}

pub fn all() -> &'static [Item] {
    static S: OnceLock<Vec<Item>> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str(include_str!("cli.json")).expect("cli.json is valid"))
}

/// The tools with the sources this device has, or could have.
pub fn list(ready: &[&str]) -> Value {
    let l = all().iter().map(|t| {
        let mut from: Vec<Package> = t
            .from
            .iter()
            .map(|(s, id)| Package {
                source: s.clone(),
                id: id.clone(),
                name: t.name.clone(),
                summary: t.summary.clone(),
                what: "cli".into(),
                ..Default::default()
            })
            .collect();
        // The system's own packages first: they are ready to use and update with everything else.
        let order = ["apt", "dnf", "zypper", "pacman", "apk", "winget", "brew", "scoop", "choco"];
        from.sort_by_key(|p| {
            (!ready.contains(&p.source.as_str()), order.iter().position(|o| *o == p.source).unwrap_or(99))
        });
        json!({ "name": t.name, "summary": t.summary, "type": "cli", "icon": "", "cat": t.cat, "cmd": t.cmd, "from": from })
    });
    json!(l.collect::<Vec<_>>())
}

/// True when a system package is one of these tools.
pub fn is(source: &str, id: &str) -> bool {
    let id = id.split(':').next().unwrap_or(id);
    all().iter().any(|t| t.from.get(source).is_some_and(|x| x == id))
}

pub fn search(q: &str, ready: &[&str]) -> Vec<Value> {
    let q = q.to_lowercase();
    let l = list(ready).as_array().cloned().unwrap_or_default();
    l.into_iter()
        .filter(|t| {
            let all = format!("{} {} {} {}", t["name"], t["cmd"], t["summary"], t["cat"]).to_lowercase();
            q.split_whitespace().all(|w| all.contains(w))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_can_be_asked_for() {
        assert!(all().len() > 80);
        for t in all() {
            assert!(!t.from.is_empty() && !t.cmd.contains(' '), "{}", t.name);
            for (s, id) in &t.from {
                assert!(crate::sources::get(s).is_some(), "{s}");
                assert!(crate::source::check_id(id).is_ok(), "{id}");
            }
        }
        assert!(is("apt", "ripgrep") && is("apt", "jq:amd64") && !is("apt", "libc6"));
        assert_eq!(list(&["cargo"])[0]["from"][0]["source"], "cargo");
        assert_eq!(search("rg", &[]).iter().filter(|t| t["name"] == "ripgrep").count(), 1);
    }
}
