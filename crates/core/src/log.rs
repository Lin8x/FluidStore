//! What happened, in words someone can copy into a message. Kept on this device only.
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

struct Log {
    lines: VecDeque<String>,
    file: Option<PathBuf>,
}
static LOG: Mutex<Log> = Mutex::new(Log { lines: VecDeque::new(), file: None });
const KEEP: usize = 1500;

/// Picks up the log of the last time, so a crash can still be read afterwards.
pub fn open(file: PathBuf) {
    let old = std::fs::read(&file).unwrap_or_default();
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    l.lines = String::from_utf8_lossy(&old)
        .lines()
        .rev()
        .take(KEEP)
        .map(String::from)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&file, l.lines.iter().map(|x| format!("{x}\n")).collect::<String>());
    l.file = Some(file);
}

pub fn note(text: &str) {
    let home =
        crate::desktop::home().map(|h| h.to_string_lossy().into_owned()).unwrap_or_else(|| "\0".into());
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    let mut new = String::new();
    for (i, line) in text.lines().map(str::trim_end).filter(|x| !x.is_empty()).take(120).enumerate() {
        // The time is UTC. The home folder's name is often a person's name.
        let line: String = line.replace(&home, "~").chars().filter(|c| !c.is_control()).take(600).collect();
        let line = if i == 0 {
            format!("{:02}:{:02}:{:02} {line}", t / 3600 % 24, t / 60 % 60, t % 60)
        } else {
            format!("         {line}")
        };
        new.push_str(&line);
        new.push('\n');
        l.lines.push_back(line);
    }
    while l.lines.len() > KEEP {
        l.lines.pop_front();
    }
    if let Some(mut f) =
        l.file.as_ref().and_then(|f| std::fs::OpenOptions::new().append(true).create(true).open(f).ok())
    {
        let _ = f.write_all(new.as_bytes());
    }
}

pub fn text() -> String {
    LOG.lock().unwrap_or_else(|e| e.into_inner()).lines.iter().cloned().collect::<Vec<_>>().join("\n")
}

pub fn clear() {
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    l.lines.clear();
    if let Some(f) = &l.file {
        let _ = std::fs::write(f, "");
    }
}
