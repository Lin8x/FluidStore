//! Android apps on Linux, through Waydroid. Waydroid runs a whole Android next to Linux and puts its
//! apps in the app menu. On an X11 desktop it needs Weston, which gives it a window to draw in.
use crate::desktop::{self, Menu};
use crate::fdroid::{self, Apk};
use crate::log;
use crate::run::{Progress, Runner, Tell};
use crate::source::{Error, Package, Plan};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

const SOCKET: &str = "fluidstore-android";
const SETUP: &str = include_str!("../../../scripts/setup-waydroid.sh");
const PLAY: &str = include_str!("../../../scripts/setup-waydroid-play.sh");
const SOON: Duration = Duration::from_secs(20);

/// Android apps are only offered where Waydroid can run them.
pub fn possible() -> bool {
    cfg!(target_os = "linux")
}

fn wayland() -> bool {
    std::env::var("WAYLAND_DISPLAY").is_ok_and(|w| !w.is_empty())
}

fn running(r: &dyn Runner) -> bool {
    r.read(&Plan::new("waydroid", &["status"]), SOON)
        .is_ok_and(|o| o.lines().any(|l| l.starts_with("Session:") && l.contains("RUNNING")))
}

pub fn ready(r: &dyn Runner) -> bool {
    possible() && r.has("waydroid") && Path::new("/var/lib/waydroid/waydroid.cfg").exists()
}

/// Why it can't run yet, in the order things have to be fixed.
pub fn state(r: &dyn Runner) -> Value {
    let kernel = Path::new("/dev/binderfs").exists()
        || Path::new("/dev/binder").exists()
        || r.read(&Plan::new("modinfo", &["binder_linux"]), SOON).is_ok();
    json!({
        "possible": possible(), "ready": ready(r), "installed": r.has("waydroid"), "kernel": kernel,
        "wayland": wayland(), "window": wayland() || r.has("weston"), "script": r.has("apt-get") && r.has("pkexec"), "play": play(), "graphics": nvidia(),
    })
}

/// True when the Android that is set up is the one with Google Play in it.
fn play() -> bool {
    std::fs::read_to_string("/var/lib/waydroid/waydroid.cfg")
        .is_ok_and(|t| t.lines().any(|l| l.starts_with("system_ota") && l.contains("GAPPS")))
}

/// "nvidia" when that is the only graphics card, which Waydroid can't use.
fn nvidia() -> &'static str {
    let l: Vec<String> = std::fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().starts_with("renderD"))
        .filter_map(|f| std::fs::read_to_string(f.path().join("device/vendor")).ok())
        .collect();
    if !l.is_empty() && l.iter().all(|v| v.trim() == "0x10de") {
        "nvidia"
    } else {
        ""
    }
}

/// Swaps Android for the one with Google Play. The Android in use now is kept next to it.
pub fn play_setup() -> Plan {
    Plan::new("bash", &["-c", PLAY, "setup-waydroid-play"]).admin()
}

/// The number Google wants before it lets this Android sign in. Reading it needs an administrator.
pub fn play_number(r: &dyn Runner, tell: Tell, stop: &AtomicBool) -> Result<String, Error> {
    start(r, tell, stop)?;
    let mut out = String::new();
    let p = Plan::new("bash", &["-c", PLAY, "setup-waydroid-play", "--number"]).admin();
    r.change(
        &p,
        &mut |p| {
            out.push_str(&p.out);
            tell(p);
        },
        stop,
    )?;
    out.lines()
        .filter_map(|l| l.trim().strip_prefix("number="))
        .map(str::trim)
        .find(|n| n.len() > 9 && n.chars().all(|c| c.is_ascii_digit()))
        .map(String::from)
        .ok_or_else(|| {
            Error::Failed(
                "Android has no number yet. Open Google Play once, wait a minute, then try again.".into(),
            )
        })
}

/// Opens Google Play inside Android: one app's page, or a search.
pub fn play_open(r: &dyn Runner, id: &str, words: &str) -> Result<(), Error> {
    let to = if !id.is_empty() {
        format!("market://details?id={}", crate::source::check_id(id)?)
    } else {
        let w: String = words
            .chars()
            .take(100)
            .flat_map(|c| {
                if c.is_ascii_alphanumeric() {
                    vec![c]
                } else {
                    c.to_string()
                        .bytes()
                        .flat_map(|b| format!("%{b:02X}").chars().collect::<Vec<_>>())
                        .collect()
                }
            })
            .collect();
        format!("market://search?q={w}&c=apps")
    };
    start(r, &mut |_| {}, &AtomicBool::new(false))?;
    say(r, &["app", "intent", "android.intent.action.VIEW", &to]);
    Ok(())
}

/// Installs Waydroid and its Android on Debian and Ubuntu. The whole script travels with the command,
/// so nothing on the disk can be swapped between the password and the start.
pub fn setup() -> Plan {
    Plan::new("bash", &["-c", SETUP, "setup-waydroid"]).admin()
}

/// Android as one screen in a window, or each app in a window of its own. X11 only has the first.
fn start(r: &dyn Runner, tell: Tell, stop: &AtomicBool) -> Result<(), Error> {
    if !ready(r) {
        return Err(Error::Failed("Android isn't set up on this computer yet.".into()));
    }
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or(Error::Unsupported)?;
    if running(r) {
        if wayland() || dir.join(SOCKET).exists() {
            return Ok(());
        }
        // Someone closed Android's window. It can't draw into a new one, so it has to start again.
        close(r)?;
    }
    tell(Progress { percent: None, step: "Starting Android".into(), ..Default::default() });
    // Waydroid shares this with Android and stops without a word when it's missing.
    if !dir.join("pulse/native").exists() {
        return Err(Error::Failed("Android needs a sound server, and none is running. Install pipewire-pulse or PulseAudio, sign in again, then try once more.".into()));
    }
    if wayland() {
        r.start(&Plan::new("waydroid", &["session", "start"]))?;
    } else {
        if !r.has("weston") {
            return Err(Error::Failed("Your desktop uses X11, so Android also needs Weston. Install the package called weston, then try again.".into()));
        }
        if !dir.join(SOCKET).exists() {
            r.start(&Plan::new(
                "weston",
                &[
                    "--backend=x11",
                    &format!("--socket={SOCKET}"),
                    "--width=1100",
                    "--height=760",
                    "--idle-time=0",
                    "--shell=kiosk-shell.so",
                ],
            ))?;
            wait(stop, Duration::from_secs(15), || dir.join(SOCKET).exists())
                .ok_or_else(|| Error::Failed("The window for Android didn't open.".into()))??;
        }
        r.start(&Plan::new(
            "env",
            &[
                &format!("WAYLAND_DISPLAY={SOCKET}"),
                "XDG_SESSION_TYPE=wayland",
                "waydroid",
                "session",
                "start",
            ],
        ))?;
    }
    wait(stop, Duration::from_secs(150), || !list(r).is_empty()).unwrap_or_else(|| {
        report(r);
        Err(Error::Failed("Android didn't start in time. Restart your computer once after setting it up, then try again. Settings, Log has the details.".into()))
    })
}

/// Android goes to sleep when nobody looks at it, and then installs and removals stay half done.
fn wake(r: &dyn Runner) {
    let asleep = r.read(&Plan::new("waydroid", &["status"]), SOON).is_ok_and(|o| o.contains("FROZEN"));
    if asleep {
        let _ = r.read(
            &Plan::new(
                "busctl",
                &[
                    "--system",
                    "call",
                    "id.waydro.Container",
                    "/ContainerManager",
                    "id.waydro.ContainerManager",
                    "Unfreeze",
                ],
            ),
            SOON,
        );
    }
}

/// Asks again and again until it is true, the time is up (nothing) or the person stops it.
fn wait(stop: &AtomicBool, most: Duration, mut done: impl FnMut() -> bool) -> Option<Result<(), Error>> {
    let t = Instant::now();
    while t.elapsed() < most {
        if stop.load(Ordering::Relaxed) {
            return Some(Err(Error::Stopped));
        }
        if done() {
            return Some(Ok(()));
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    None
}

/// Package names Android has right now. Empty while it is starting.
fn list(r: &dyn Runner) -> Vec<String> {
    wake(r);
    let o = r.read(&Plan::new("waydroid", &["app", "list"]), SOON).unwrap_or_default();
    o.lines().filter_map(|l| l.strip_prefix("packageName: ")).map(|l| l.trim().to_string()).collect()
}

fn entry(id: &str) -> Option<PathBuf> {
    Some(desktop::data_home()?.join("applications").join(format!("waydroid.{id}.desktop")))
}

fn changed(id: &str) -> Option<SystemTime> {
    std::fs::metadata(entry(id)?).ok()?.modified().ok()
}

/// Android apps in the app menu. Their versions are the ones FluidStore wrote down when it installed them.
pub fn here(menu: &Menu, apps: &[Apk], saved: &Value) -> Vec<Package> {
    let l = menu.entries.iter().filter(|e| !e.hidden);
    let l = l.filter_map(|e| {
        Some((e, e.path.file_name()?.to_str()?.strip_prefix("waydroid.")?.strip_suffix(".desktop")?))
    });
    l.map(|(e, id)| {
        // Which catalog it came from was written down. Older notes don't say, so the first one counts.
        let from = note(saved, id).map(|n| n["repo"].as_str().unwrap_or(""));
        let a = from.and_then(|f| apps.iter().find(|a| a.id == id && (f.is_empty() || a.repo == f)));
        let base = a.map(fdroid::package).unwrap_or(Package {
            source: from.filter(|f| !f.is_empty()).map_or("android".into(), fdroid::source),
            id: id.into(),
            name: e.name.clone(),
            what: "android".into(),
            icon: menu.icon(&e.icon),
            ..Default::default()
        });
        Package {
            version: note(saved, id).and_then(|n| n["version"].as_str()).unwrap_or("").into(),
            opens: true,
            ..base
        }
    })
    .collect()
}

fn note<'a>(saved: &'a Value, id: &str) -> Option<&'a Value> {
    saved.as_array()?.iter().find(|x| x["android"] == id)
}

pub fn updates(here: &[Package], apps: &[Apk], saved: &Value) -> Vec<Package> {
    let l = here.iter().filter_map(|p| {
        let a = apps.iter().find(|a| a.id == p.id && fdroid::source(&a.repo) == p.source)?;
        // The number decides: two versions can carry the same name.
        (a.number > note(saved, &p.id)?["number"].as_u64()?)
            .then(|| Package { new_version: a.version.clone(), ..p.clone() })
    });
    l.collect()
}

/// Installs or updates one app, and says what to remember about it.
pub fn install(r: &dyn Runner, a: &Apk, dir: &Path, tell: Tell, stop: &AtomicBool) -> Result<Value, Error> {
    start(r, tell, stop)?;
    let file = dir.join(format!("{}.apk", a.id));
    std::fs::create_dir_all(dir).map_err(|e| Error::Failed(e.to_string()))?;
    let done = r.download(&a.file, &file, tell, stop).and_then(|got| {
        if got != a.sha256 {
            return Err(Error::Failed(
                "The download doesn't match what the catalog says, so it was thrown away.".into(),
            ));
        }
        tell(Progress { percent: Some(100), step: "Installing in Android".into(), ..Default::default() });
        // Waking it up first also makes the time below mean something.
        let had = list(r).contains(&a.id);
        let before = changed(&a.id);
        r.read(
            &Plan::new("waydroid", &["app", "install", &file.to_string_lossy()]),
            Duration::from_secs(120),
        )?;
        // Waydroid returns before Android is done, and doesn't say when Android refuses.
        let ok = wait(stop, Duration::from_secs(90), || {
            if had {
                changed(&a.id) != before
            } else {
                list(r).contains(&a.id)
            }
        });
        ok.unwrap_or_else(|| {
            Err(Error::Failed(if had {
                "Android didn't take the update. If this app came from somewhere else, remove it first."
                    .into()
            } else {
                "Android didn't accept this app.".into()
            }))
        })
    });
    if done.is_ok() {
        // The app menu entry comes a moment later. Apps without a screen of their own never get one.
        let _ = wait(stop, Duration::from_secs(12), || changed(&a.id).is_some());
    }
    let _ = std::fs::remove_file(&file);
    if done.as_ref().is_err_and(|e| *e != Error::Stopped) {
        report(r);
    }
    done.map(|_| json!({ "android": a.id, "version": a.version, "number": a.number, "repo": a.repo }))
}

pub fn remove(r: &dyn Runner, id: &str, tell: Tell, stop: &AtomicBool) -> Result<(), Error> {
    let id = crate::source::check_id(id)?;
    start(r, tell, stop)?;
    let gone = || !list(r).iter().any(|x| x == id);
    say(r, &["app", "remove", id]);
    if let Some(d) = wait(stop, Duration::from_secs(10), gone) {
        return d;
    }
    // Waydroid's own way doesn't always work. Then Android asks the person in its own window.
    log::note(&format!("{id} is still in Android, so Android asks to remove it"));
    tell(Progress {
        percent: None,
        step: "Press OK in the Android window to remove it".into(),
        ..Default::default()
    });
    say(r, &["app", "intent", "android.intent.action.DELETE", &format!("package:{id}")]);
    wait(stop, Duration::from_secs(90), gone).unwrap_or_else(|| {
        report(r);
        Err(Error::Failed("The app is still in Android. Press and hold its icon there to remove it. Settings, Log has the details.".into()))
    })
}

/// Runs a Waydroid command and writes down what it says. Waydroid reports trouble only in words.
fn say(r: &dyn Runner, args: &[&str]) {
    let o = r.read(&Plan::new("waydroid", args), Duration::from_secs(120));
    log::note(&format!("waydroid {}\n{}", args.join(" "), o.unwrap_or_else(|e| e.to_string())));
}

/// Everything about Android that helps to find out what went wrong.
fn report(r: &dyn Runner) {
    for (p, a) in [
        ("waydroid", vec!["status"]),
        ("waydroid", vec!["app", "list"]),
        ("tail", vec!["-n", "60", "/var/lib/waydroid/waydroid.log"]),
        ("lspci", vec![]),
    ] {
        let o = r.read(&Plan::new(p, &a), SOON).unwrap_or_else(|e| e.to_string());
        let o: Vec<&str> = o
            .lines()
            .filter(|l| p != "lspci" || l.contains("VGA") || l.contains("3D"))
            .filter(|l| !l.starts_with('\t') && !l.starts_with("categories"))
            .collect();
        log::note(&format!("{p} {}\n{}", a.join(" "), o.join("\n")));
    }
    log::note(&format!(
        "desktop: {} {}",
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        std::env::var("XDG_SESSION_TYPE").unwrap_or_default()
    ));
}

pub fn open(r: &dyn Runner, id: &str) -> Result<(), Error> {
    let id = crate::source::check_id(id)?;
    start(r, &mut |_| {}, &AtomicBool::new(false))?;
    say(r, &["app", "launch", id]);
    Ok(())
}

/// Closes Android and, on X11, its window.
pub fn close(r: &dyn Runner) -> Result<(), Error> {
    r.read(&Plan::new("waydroid", &["session", "stop"]), Duration::from_secs(60))?;
    if !wayland() {
        let _ = r.read(&Plan::new("pkill", &["-f", "--", &format!("--socket={SOCKET}")]), SOON);
        std::thread::sleep(Duration::from_millis(800));
    }
    Ok(())
}
