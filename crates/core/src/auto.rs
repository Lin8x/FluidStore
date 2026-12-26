//! Automatic updates. The system starts FluidStore for a moment every few hours, without a window, so
//! nothing has to stay open. A systemd timer does that on Linux and the Task Scheduler on Windows.
use crate::desktop;
use crate::run::Runner;
use crate::source::{Error, Plan};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

const UNIT: &str = "fluidstore-updates";
const SOON: Duration = Duration::from_secs(20);

/// What the person chose in Settings, Updates.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// Hours between two looks. 0 means only when asked.
    pub every: u64,
    /// Install what needs no password. Otherwise only tell.
    pub install: bool,
    /// Apps that stay current either way, as "source:id".
    pub keep: Vec<String>,
    pub tell: bool,
    pub off: Vec<String>,
}

pub fn choice(s: &Value) -> Choice {
    let list = |k: &str| {
        s[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
    };
    Choice {
        every: s["every"].as_u64().unwrap_or(24).min(24 * 60),
        install: s["auto"] == "install",
        keep: list("keep"),
        tell: s["tell"].as_bool().unwrap_or(true),
        off: list("off"),
    }
}

/// True when enough time went by. A little early counts too, so a daily look doesn't drift.
pub fn due(checked: f64, now: f64, every: u64) -> bool {
    every > 0 && now - checked > every as f64 * 3600.0 * 0.9
}

/// Sources that change things without a password, so they work with nobody there.
pub fn quiet(source: &str) -> bool {
    ["flatpak", "fluid", "link", "kde", "gnome", "brew", "npm", "pipx", "winget", "scoop"].contains(&source)
}

/// The program to start: the AppImage itself, not the folder it opens for a moment.
fn program() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| std::env::current_exe().ok())
}

fn service(exe: &Path) -> String {
    let p = exe
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    format!("[Unit]\nDescription=FluidStore looks for app updates\n\n[Service]\nType=oneshot\nExecStart=\"{p}\" --background\nNice=10\n")
}

fn timer(every: u64) -> String {
    format!("[Unit]\nDescription=FluidStore looks for app updates every {every} hours\n\n[Timer]\nOnActiveSec=10min\nOnStartupSec=10min\nOnUnitActiveSec={every}h\nRandomizedDelaySec=5min\n\n[Install]\nWantedBy=timers.target\n")
}

fn units() -> Option<PathBuf> {
    // As root it works for the whole computer, whoever is signed in.
    if crate::run::is_root() {
        return Some("/etc/systemd/system".into());
    }
    let c = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    Some(c.or_else(|| desktop::home().map(|h| h.join(".config")))?.join("systemd/user"))
}

pub fn possible(r: &dyn Runner) -> bool {
    cfg!(windows) || (r.has("systemctl") && Path::new("/run/systemd/system").exists())
}

/// Turns the background look on or off, and always writes where FluidStore is right now.
pub fn schedule(r: &dyn Runner, on: bool, every: u64) -> Result<(), Error> {
    let on = on && every > 0;
    let exe = program().ok_or(Error::Unsupported)?;
    if cfg!(windows) {
        if !on {
            let _ = r.read(&Plan::new("schtasks", &["/Delete", "/F", "/TN", UNIT]), SOON);
            return Ok(());
        }
        let (unit, n) = if every < 24 { ("HOURLY", every) } else { ("DAILY", (every / 24).min(365)) };
        let run = format!("\"{}\" --background", exe.display());
        return r
            .read(
                &Plan::new(
                    "schtasks",
                    &["/Create", "/F", "/TN", UNIT, "/SC", unit, "/MO", &n.to_string(), "/TR", &run],
                ),
                SOON,
            )
            .map(|_| ());
    }
    if !possible(r) {
        return if on {
            Err(Error::Failed("This needs systemd, which this computer doesn't use. FluidStore still looks while it's open.".into()))
        } else {
            Ok(())
        };
    }
    let dir = units().ok_or(Error::Unsupported)?;
    let (s, t) = (dir.join(format!("{UNIT}.service")), dir.join(format!("{UNIT}.timer")));
    let user: &[&str] = if crate::run::is_root() { &["--system"] } else { &["--user"] };
    let ctl = |a: &[&str]| r.read(&Plan::new("systemctl", &[user, a].concat()), SOON);
    if !on {
        if t.exists() {
            let _ = ctl(&["disable", "--now", &format!("{UNIT}.timer")]);
            let _ = (std::fs::remove_file(&s), std::fs::remove_file(&t));
            let _ = ctl(&["daemon-reload"]);
        }
        return Ok(());
    }
    let io = |e: std::io::Error| Error::Failed(e.to_string());
    let same = |p: &Path, x: &str| std::fs::read_to_string(p).is_ok_and(|o| o == x);
    if same(&s, &service(&exe)) && same(&t, &timer(every)) {
        return Ok(());
    }
    std::fs::create_dir_all(&dir).map_err(io)?;
    std::fs::write(&s, service(&exe)).and_then(|_| std::fs::write(&t, timer(every))).map_err(io)?;
    ctl(&["daemon-reload"])?;
    ctl(&["enable", &format!("{UNIT}.timer")])?;
    ctl(&["restart", &format!("{UNIT}.timer")]).map(|_| ())
}

/// A message on the desktop.
pub fn notify(r: &dyn Runner, title: &str, text: &str) {
    if cfg!(windows) {
        // The words travel as variables, so nothing in a name is read as a command.
        let script = "$t = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; $x = $t::GetTemplateContent(1); $n = $x.GetElementsByTagName('text'); [void]$n.Item(0).AppendChild($x.CreateTextNode($env:FS_TITLE)); [void]$n.Item(1).AppendChild($x.CreateTextNode($env:FS_TEXT)); $t::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($x))";
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("FS_TITLE", title)
            .env("FS_TEXT", text);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        let _ = c.status();
    } else if r.has("notify-send") {
        let _ = r.read(
            &Plan::new("notify-send", &["--app-name=FluidStore", "--icon=fluidstore", "--", title, text]),
            SOON,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_choice_and_knows_when_it_is_time() {
        let c = choice(&json!({}));
        assert_eq!((c.every, c.install, c.tell), (24, false, true));
        let c = choice(&json!({ "every": 6, "auto": "install", "keep": ["flatpak:org.example.P", 3] }));
        assert_eq!((c.every, c.install, c.keep.len()), (6, true, 1));
        assert!(due(0.0, 1e6, 24) && !due(1e6 - 60.0, 1e6, 1) && !due(0.0, 1e9, 0));
        assert!(quiet("flatpak") && !quiet("apt") && !quiet("snap"));
    }

    #[test]
    fn a_strange_path_stays_one_path() {
        let s = service(Path::new("/home/a \"b\"/100%/$x.appimage"));
        assert!(s.contains("ExecStart=\"/home/a \\\"b\\\"/100%%/$$x.appimage\" --background\n"), "{s}");
        assert!(timer(6).contains("OnUnitActiveSec=6h"));
    }
}
