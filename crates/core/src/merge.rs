//! Joins the same app from different sources into one result.
use crate::fdroid;
use crate::source::{Kind, Package};
use crate::sources;
use crate::version::newer;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Merged {
    pub name: String,
    pub summary: String,
    #[serde(rename = "type")]
    pub what: String,
    pub icon: String,
    /// The catalog's id, when the catalog knows this app.
    pub flathub: String,
    /// Maker, license and so on, from the catalog.
    pub extra: serde_json::Value,
    /// The copies, in the order the sources were given (the person's preference).
    pub from: Vec<Package>,
}

/// Two copies are the same app when their names match without case, spaces and punctuation.
/// Names that say nothing on their own stay apart, so unrelated tools never get joined. So do
/// places where anyone can publish under any name (npm, Docker Hub and the like): a stranger's
/// package must never look like another copy of an app people trust.
fn key(p: &Package) -> String {
    // Android apps carry the same id in every catalog.
    if fdroid::is(&p.source) {
        return format!("android:{}", p.id);
    }
    let k = plain(&p.name);
    if open_to_all(&p.source)
        || k.chars().count() < 3
        || ["app", "client", "core", "desktop", "server", "tool", "tools"].contains(&k.as_str())
    {
        return format!("{}:{}", p.source, p.id);
    }
    k
}

pub fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Anyone can publish here under any name. A website is also never the same thing as an app.
pub fn open_to_all(source: &str) -> bool {
    source == "web"
        || ["kde", "gnome"].contains(&source)
        || fdroid::is(source)
        || sources::get(source).is_some_and(|s| matches!(s.kind(), Kind::Dev | Kind::Servers))
}

pub fn merge(all: Vec<Package>) -> Vec<Merged> {
    let mut at = std::collections::HashMap::new();
    let mut out: Vec<Merged> = vec![];
    for p in all {
        let i = *at.entry(key(&p)).or_insert_with(|| {
            out.push(Merged {
                name: p.name.clone(),
                summary: String::new(),
                what: p.what.clone(),
                icon: p.icon.clone(),
                flathub: String::new(),
                extra: serde_json::Value::Null,
                from: vec![],
            });
            out.len() - 1
        });
        let m = &mut out[i];
        if m.summary.is_empty() {
            m.summary = p.summary.clone();
        }
        if m.icon.is_empty() {
            m.icon = p.icon.clone();
        }
        // A store knows an app is an app; a package manager only knows it is a package.
        if m.what.is_empty() || m.what == "package" {
            m.what = p.what.clone();
        }
        // Package managers write names in lower case; a store's spelling is nicer.
        if m.name == m.name.to_lowercase() && p.name != p.name.to_lowercase() {
            m.name = p.name.clone();
        }
        match m.from.iter_mut().find(|q| q.source == p.source) {
            Some(q) if q.id == p.id => {
                if newer(&p.version, &q.version) {
                    *q = p;
                }
            }
            _ => m.from.push(p),
        }
    }
    out
}

/// Best matches first: the name itself, then names that start with it, then the rest.
pub fn rank(v: &mut [Merged], q: &str) {
    let q = q.trim().to_lowercase();
    v.sort_by_key(|m| {
        let n = m.name.to_lowercase();
        let place = if n == q {
            0
        } else if n.starts_with(&q) {
            1
        } else if n.contains(&q) {
            2
        } else {
            3
        };
        (place, std::cmp::Reverse(m.from.len()), n.len())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(source: &str, id: &str, name: &str, version: &str) -> Package {
        Package {
            source: source.into(),
            id: id.into(),
            name: name.into(),
            version: version.into(),
            ..Default::default()
        }
    }

    #[test]
    fn joins_copies_and_ranks() {
        let mut m = merge(vec![
            p("apt", "pigment-helper", "pigment-helper", "1"),
            p("apt", "pigment", "pigment", "3.9"),
            p("flatpak", "org.example.Pigment", "Pigment", "4.2"),
            p("flatpak", "org.example.Pigment", "Pigment", "4.3"),
            p("npm", "pigment", "pigment", "99"),
            p("docker", "someone/pigment", "pigment", ""),
        ]);
        assert_eq!(m.len(), 4, "a stranger's npm or Docker package never joins a real app");
        rank(&mut m, "Pigment");
        assert_eq!(
            (m[0].name.as_str(), m[0].from.len(), m[0].from[1].version.as_str()),
            ("Pigment", 2, "4.3")
        );
        assert_eq!(m[3].name, "pigment-helper");
    }

    #[test]
    fn stays_fast_with_100_000_results() {
        let l = (0..100_000)
            .map(|i| p(["apt", "snap"][i % 2], &format!("a{}", i / 2), &format!("sample {}", i / 2), "1.0"))
            .collect();
        let t = std::time::Instant::now();
        assert_eq!(merge(l).len(), 50_000);
        assert!(t.elapsed().as_secs() < 3, "{:?}", t.elapsed());
    }
}
