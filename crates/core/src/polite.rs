//! Asking websites politely, so none of them has to turn FluidStore away: answers are kept for a while, at
//! most four questions go to one website at a time, and when a website asks for a break it gets one.
use crate::source::Error;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

const API: &str = "https://api.github.com/";
/// Questions to one website at the same time.
const AT_ONCE: u32 = 4;
const DAY: u64 = 86_400;

/// An answer from before.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub at: u64,
    pub etag: String,
    #[serde(skip)]
    pub body: String,
}

#[derive(Default)]
pub struct Polite {
    dir: Mutex<Option<PathBuf>>,
    memory: Mutex<HashMap<String, Kept>>,
    waits: Mutex<HashMap<String, u64>>,
    busy: Mutex<HashMap<String, u32>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn host(url: &str) -> &str {
    url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("")
}

/// Seconds since 1970 of "2026-12-27T10:00:00Z".
pub fn seconds(t: &str) -> Option<u64> {
    let n = |a: usize, b: usize| t.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + d - 1 - 719_468;
    u64::try_from(days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?).ok()
}

/// How long an answer stays good, in seconds. 0 means it is asked again each time.
fn good_for(url: &str, body: &str, now: u64) -> u64 {
    if url.starts_with(API) && url.contains("/releases/tags/") {
        // A release hardly changes, but its files can still be on their way in the first day.
        let at = body.split("\"published_at\"").nth(1).and_then(|t| seconds(t.split('"').nth(1)?));
        return if at.is_some_and(|a| a + DAY < now) { 7 * DAY } else { 600 };
    }
    if url.starts_with(API) && (url.contains("/search/repositories") || url.contains("/repos?")) {
        return 600;
    }
    match host(url) {
        "flathub.org" | "api.kde-look.org" | "store.kde.org" | "www.pling.com" | "api.opendesktop.org" => {
            1800
        }
        "extensions.gnome.org" => 1800,
        "api.snapcraft.io" | "community.chocolatey.org" => 600,
        _ => 0,
    }
}

/// Answers about the person, or about the limit itself, are never kept.
fn keeps(url: &str) -> bool {
    !(url.starts_with("https://api.github.com/user") || url.starts_with("https://api.github.com/rate_limit"))
}

/// How long a website wants to be left alone, when this answer says so.
pub fn pause(status: u16, head: &dyn Fn(&str) -> String, body: &str, now: u64) -> Option<u64> {
    if !matches!(status, 403 | 429 | 503) {
        return None;
    }
    let after = head("retry-after").trim().parse::<u64>().ok();
    let reset = head("x-ratelimit-reset").trim().parse::<u64>().ok().map(|t| t.saturating_sub(now));
    let used_up = status != 503 && head("x-ratelimit-remaining").trim() == "0";
    let s = match (after, reset) {
        (Some(s), _) => s,
        (_, Some(s)) if used_up => s,
        _ if status == 429 || used_up => 60,
        _ if status == 403 && body.to_lowercase().contains("rate limit") => 60,
        _ => return None,
    };
    Some(s.clamp(1, 6 * 3600))
}

fn spoken(s: u64) -> String {
    match s.div_ceil(60) {
        0 | 1 => "a minute".into(),
        m @ 2..=90 => format!("{m} minutes"),
        m => format!("{} hours", m.div_ceil(60)),
    }
}

/// Lets the next question through when it is dropped.
pub struct Turn<'a>(&'a Polite, String);
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if let Some(n) = lock(&self.0.busy).get_mut(&self.1) {
            *n = n.saturating_sub(1);
        }
    }
}

impl Polite {
    /// Where answers are kept between starts.
    pub fn keep_in(&self, dir: PathBuf) {
        if let Ok(t) = std::fs::read_to_string(dir.join("waits.json")) {
            *lock(&self.waits) = serde_json::from_str(&t).unwrap_or_default();
        }
        // Answers nobody asked for in a month go.
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            if old.is_some_and(|d| d > Duration::from_secs(30 * DAY)) {
                let _ = std::fs::remove_file(f.path());
            }
        }
        *lock(&self.dir) = Some(dir);
    }

    fn file(&self, url: &str) -> Option<PathBuf> {
        use sha2::{Digest, Sha256};
        let name: String = Sha256::digest(url).iter().take(16).map(|b| format!("{b:02x}")).collect();
        lock(&self.dir).as_ref().map(|d| d.join(name))
    }

    fn write(&self, to: PathBuf, text: &str) {
        let part = to.with_extension(format!("{}.part", std::process::id()));
        let _ = to
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&part, text))
            .and_then(|_| std::fs::rename(&part, &to));
    }

    pub fn last(&self, key: &str) -> Option<Kept> {
        if let Some(k) = lock(&self.memory).get(key) {
            return Some(k.clone());
        }
        let t = std::fs::read_to_string(self.file(key)?).ok()?;
        let (head, body) = t.split_once('\n')?;
        let k = Kept { body: body.into(), ..serde_json::from_str(head).ok()? };
        lock(&self.memory).insert(key.into(), k.clone());
        Some(k)
    }

    /// Whether an answer from before still counts.
    pub fn fresh(&self, url: &str, k: &Kept) -> bool {
        let now = now();
        k.at <= now && now - k.at < good_for(url, &k.body, now)
    }

    /// Remembers an answer. `disk` is off for what someone typed and for their own projects.
    pub fn remember(&self, key: &str, url: &str, etag: &str, body: &str, disk: bool) {
        let k = Kept { at: now(), etag: etag.into(), body: body.into() };
        if !keeps(url) || (etag.is_empty() && good_for(url, body, k.at) == 0) || body.len() > 4 << 20 {
            return;
        }
        if disk {
            if let (Some(f), Ok(h)) = (self.file(key), serde_json::to_string(&k)) {
                self.write(f, &format!("{h}\n{body}"));
            }
        }
        let mut m = lock(&self.memory);
        if m.len() > 400 {
            m.clear();
        }
        m.insert(key.into(), k);
    }

    pub fn wait_for(&self, host: &str, seconds: u64) {
        crate::log::note(&format!("{host} asks for a break of {seconds} s"));
        let t = {
            let mut w = lock(&self.waits);
            w.retain(|_, t| *t > now());
            w.insert(host.into(), now() + seconds);
            serde_json::to_string(&*w).unwrap_or_default()
        };
        let f = lock(&self.dir).as_ref().map(|d| d.join("waits.json"));
        if let Some(f) = f {
            self.write(f, &t);
        }
    }

    /// Someone connected an account, which has a limit of its own.
    pub fn forgive(&self, host: &str) {
        lock(&self.waits).remove(host);
    }

    /// Seconds a website still wants to be left alone.
    pub fn waits(&self, host: &str) -> Option<u64> {
        lock(&self.waits).get(host).and_then(|t| t.checked_sub(now())).filter(|s| *s > 0)
    }

    /// Four at a time for each website. Nobody waits forever: a stuck question ends by its own time limit.
    pub fn turn(&self, host: &str) -> Turn<'_> {
        loop {
            {
                let mut b = lock(&self.busy);
                let n = b.entry(host.into()).or_insert(0);
                if *n < AT_ONCE {
                    *n += 1;
                    return Turn(self, host.into());
                }
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

/// The plain words for a break, so nobody looks for the fault in their own connection.
pub fn busy(host: &str, seconds: u64, account: bool) -> Error {
    let (name, more) = match host {
        "api.github.com" | "github.com" if account => ("GitHub", ""),
        "api.github.com" => ("GitHub", " If you connect GitHub in Settings, it allows many more questions."),
        "github.com" => ("GitHub", ""),
        "flathub.org" => ("Flathub", ""),
        "api.snapcraft.io" => ("The Snap Store", ""),
        h => (h, ""),
    };
    Error::Failed(format!("{name} got too many questions and wants a break of {}. Your internet connection is fine. FluidStore asks again after that.{more}", spoken(seconds)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_website_that_wants_a_break_is_understood() {
        let ask = |status, l: &[(&str, &str)], body: &str| {
            let l: Vec<(String, String)> = l.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            pause(status, &|k| l.iter().find(|x| x.0 == k).map_or(String::new(), |x| x.1.clone()), body, 1000)
        };
        assert_eq!(ask(403, &[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "1600")], ""), Some(600));
        assert_eq!(ask(429, &[("retry-after", "30")], ""), Some(30));
        assert_eq!(ask(429, &[], ""), Some(60));
        assert_eq!(ask(403, &[], "You have exceeded a secondary rate limit"), Some(60));
        assert_eq!(ask(503, &[("retry-after", "5")], ""), Some(5));
        assert_eq!(ask(403, &[("x-ratelimit-remaining", "41")], "Forbidden"), None, "a plain no is a no");
        assert_eq!(ask(503, &[], ""), None);
        assert_eq!(ask(404, &[("retry-after", "5")], ""), None);
    }

    #[test]
    fn dates_and_how_long_answers_stay_good() {
        assert_eq!(seconds("1970-01-02T00:00:01Z"), Some(86_401));
        assert_eq!(seconds("2026-12-27T10:20:30Z"), Some(1_798_366_830));
        assert_eq!(seconds("soon"), None);
        let (u, now) = ("https://api.github.com/repos/a/b/releases/tags/v1", 1_798_366_830);
        assert_eq!(good_for(u, r#"{"published_at": "2026-12-27T10:00:00Z"}"#, now), 600);
        assert_eq!(good_for(u, r#"{"published_at":"2026-12-01T10:00:00Z"}"#, now), 7 * DAY);
        assert_eq!(good_for("https://example.org/", "", now), 0);
    }

    #[test]
    fn answers_and_breaks_outlive_a_restart() {
        let d = std::env::temp_dir().join(format!("fluidstore-polite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let u = "https://flathub.org/api/v2/x";
        let a = Polite::default();
        a.keep_in(d.clone());
        a.remember(u, u, "\"e\"", "one\ntwo", true);
        a.remember("https://api.github.com/user", "https://api.github.com/user", "\"e\"", "me", true);
        a.wait_for("flathub.org", 100);
        let b = Polite::default();
        b.keep_in(d.clone());
        let k = b.last(u).unwrap();
        assert_eq!((k.body.as_str(), k.etag.as_str(), b.fresh(u, &k)), ("one\ntwo", "\"e\"", true));
        assert!(b.last("https://api.github.com/user").is_none(), "nothing about the person is kept");
        assert!(b.waits("flathub.org").is_some_and(|s| s > 90) && b.waits("example.org").is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn four_questions_at_a_time() {
        let p = Polite::default();
        let most = Mutex::new((0u32, 0u32));
        std::thread::scope(|t| {
            for _ in 0..12 {
                t.spawn(|| {
                    let _turn = p.turn("example.org");
                    {
                        let mut m = lock(&most);
                        m.0 += 1;
                        m.1 = m.1.max(m.0);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                    lock(&most).0 -= 1;
                });
            }
        });
        assert!(lock(&most).1 <= 4);
    }
}
