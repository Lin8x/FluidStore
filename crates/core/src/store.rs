//! What FluidStore remembers: settings, history, links and catalogs, in one readable file.
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Store {
    path: Option<PathBuf>,
    data: Mutex<Value>,
}

const KEYS: &[&str] = &["settings", "history", "links", "catalogs", "repos", "publish", "own"];
const HISTORY: usize = 500;

impl Store {
    pub fn open(path: Option<PathBuf>) -> Store {
        let read = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        let mut v: Value = read.as_ref().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null);
        if !v.is_object() {
            // Never write over a file that couldn't be read: set it aside first.
            if let (Some(p), Some(_)) = (&path, &read) {
                let _ = std::fs::rename(p, p.with_extension("broken.json"));
            }
            v = json!({});
        }
        for k in KEYS {
            if v[k].is_null() {
                v[k] = if *k == "settings" { json!({}) } else { json!([]) };
            }
        }
        Store { path, data: Mutex::new(v) }
    }

    /// The folder everything is kept in.
    pub fn dir(&self) -> Option<PathBuf> {
        self.path.as_ref().and_then(|p| p.parent()).map(Into::into)
    }

    pub fn get(&self, key: &str) -> Value {
        self.data.lock().unwrap()[key].clone()
    }

    pub fn all(&self) -> Value {
        self.data.lock().unwrap().clone()
    }

    pub fn change<T>(&self, key: &str, f: impl FnOnce(&mut Value) -> T) -> Result<T, String> {
        if !KEYS.contains(&key) {
            return Err("There is nothing saved under that name.".into());
        }
        let mut d = self.data.lock().unwrap();
        // Automatic updates run in a process of their own and write here too, so take what is newest.
        if let Some(v) = self
            .path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            for k in KEYS {
                if !v[k].is_null() {
                    d[*k] = v[k].clone();
                }
            }
        }
        let out = f(&mut d[key]);
        if let Some(p) = &self.path {
            let e = |e: std::io::Error| e.to_string();
            std::fs::create_dir_all(p.parent().unwrap_or(p)).map_err(e)?;
            let tmp = p.with_extension("tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&*d).unwrap_or_default()).map_err(e)?;
            std::fs::rename(&tmp, p).map_err(e)?;
        }
        Ok(out)
    }

    pub fn note(&self, what: &str, source: &str, id: &str, name: &str) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = self.change("history", |h| {
            if let Some(l) = h.as_array_mut() {
                l.insert(0, json!({ "what": what, "source": source, "id": id, "name": name, "time": t }));
                l.truncate(HISTORY);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_never_loses_a_broken_file() {
        let d = std::env::temp_dir().join(format!("fs-store-{}", std::process::id()));
        let p = d.join("store.json");
        let s = Store::open(Some(p.clone()));
        s.change("settings", |v| v["theme"] = json!("dark")).unwrap();
        for i in 0..HISTORY + 5 {
            s.note("Installed", "snap", &i.to_string(), "x");
        }
        let s = Store::open(Some(p.clone()));
        assert_eq!(s.get("settings")["theme"], "dark");
        assert_eq!(s.get("history").as_array().unwrap().len(), HISTORY);
        assert!(s.change("other", |_| ()).is_err());
        std::fs::write(&p, "{ broken").unwrap();
        assert_eq!(Store::open(Some(p.clone())).get("settings"), json!({}));
        assert_eq!(std::fs::read_to_string(d.join("store.broken.json")).unwrap(), "{ broken");
        std::fs::remove_dir_all(d).unwrap();
    }
}
