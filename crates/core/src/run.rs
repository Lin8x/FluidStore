use crate::log;
use crate::polite::{self, Polite};
use crate::source::{Error, Plan};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How far a change is: a percentage when the tool says one, and its latest words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub percent: Option<u8>,
    pub step: String,
    /// What the tool printed since the last time, for people who want to watch.
    pub out: String,
}

pub type Tell<'a> = &'a mut dyn FnMut(Progress);

/// Everything that reaches outside: commands and the network. Tests use a fake one, so they never
/// touch the computer's packages.
pub trait Runner: Send + Sync {
    fn has(&self, program: &str) -> bool;
    fn read(&self, plan: &Plan, timeout: Duration) -> Result<String, Error>;
    /// Runs a change, with the system's permission prompt when it needs one.
    fn change(&self, plan: &Plan, tell: Tell, stop: &AtomicBool) -> Result<(), Error>;
    /// Starts something that keeps running on its own.
    fn start(&self, plan: &Plan) -> Result<(), Error>;
    fn fetch(&self, url: &str, post: Option<&str>) -> Result<String, Error>;
    /// Where an address sends people on to, without going there.
    fn leads_to(&self, _url: &str) -> Option<String> {
        None
    }
    /// A folder for answers that are good for a while.
    fn keep_in(&self, _dir: std::path::PathBuf) {}
    /// The person's own GitHub token, only ever sent to api.github.com. Empty takes it away.
    fn github(&self, _token: &str) {}
    /// One call to GitHub's own interface, as the person. `path` starts with a slash.
    fn api(&self, _method: &str, _path: &str, _body: Option<&serde_json::Value>) -> Result<Reply, Error> {
        Err(Error::Unsupported)
    }
    /// Saves a web address to a file and returns its SHA-256.
    fn download(&self, url: &str, to: &Path, tell: Tell, stop: &AtomicBool) -> Result<String, Error>;
}

/// What GitHub answered. A refusal is an answer too, so `status` has to be looked at.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub status: u16,
    pub body: serde_json::Value,
    /// What the person's token may do, when GitHub says so.
    pub scopes: Option<String>,
}

pub struct System {
    web: ureq::Agent,
    github: std::sync::Mutex<String>,
    polite: std::sync::Arc<Polite>,
    /// Someone types in a terminal: ask for the password there, not in a window.
    terminal: bool,
}

impl System {
    pub fn in_terminal() -> Self {
        System { terminal: true, ..Self::default() }
    }
}

/// What gives a command administrator rights in a terminal.
fn sudo() -> Option<&'static str> {
    ["sudo", "doas"].into_iter().find(|p| find(p).is_some())
}

/// Asks for the password in the terminal before anything starts, so it isn't asked halfway.
pub fn unlock() -> Result<(), String> {
    if is_root() || !cfg!(target_os = "linux") {
        return Ok(());
    }
    match sudo() {
        Some("sudo") => {
            let ok = Command::new("sudo").arg("-v").status().is_ok_and(|s| s.success());
            ok.then_some(()).ok_or_else(|| "Permission wasn't given, so nothing changed.".into())
        }
        Some(_) => Ok(()),
        None => Err("This needs an administrator, and there is no sudo here. Run it as root.".into()),
    }
}

fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

const GITHUB: &str = "https://api.github.com/";

impl Default for System {
    fn default() -> Self {
        let c = ureq::Agent::config_builder()
            .https_only(true)
            .timeout_connect(Some(Duration::from_secs(12)))
            .timeout_recv_response(Some(Duration::from_secs(25)))
            .timeout_recv_body(Some(Duration::from_secs(1800)))
            .timeout_per_read(Some(Duration::from_secs(40)))
            .user_agent(concat!("FluidStore/", env!("CARGO_PKG_VERSION")))
            .build();
        System { web: c.into(), github: Default::default(), polite: Default::default(), terminal: false }
    }
}

fn command(program: &str) -> Command {
    // On Windows many tools are .cmd shims, which need their full path.
    let mut c = match find(program).filter(|_| cfg!(windows)) {
        Some(p) => Command::new(p),
        None => Command::new(program),
    };
    clean(&mut c);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // No console window flashing up.
    }
    c
}

/// An AppImage adds its own folders to the environment. Programs started from here must not load
/// libraries from inside FluidStore.
pub fn clean(c: &mut Command) {
    let Some(dir) = std::env::var("APPDIR").ok().filter(|d| d.len() > 1) else { return };
    for (k, v) in std::env::vars() {
        if let Some(v) = without(&v, &dir) {
            if v.is_empty() {
                c.env_remove(&k);
            } else {
                c.env(&k, v);
            }
        }
    }
    for k in ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GDK_BACKEND", "GTK_THEME"] {
        c.env_remove(k);
    }
}

/// The value without the parts that point into `dir`, or nothing when there were none.
fn without(value: &str, dir: &str) -> Option<String> {
    value.contains(dir).then(|| {
        value.split(':').filter(|p| !p.starts_with(dir) && !p.is_empty()).collect::<Vec<_>>().join(":")
    })
}

pub fn find(program: &str) -> Option<std::path::PathBuf> {
    let exts: &[&str] = if cfg!(windows) { &["exe", "cmd", "bat"] } else { &[""] };
    std::env::split_paths(&std::env::var_os("PATH")?).find_map(|d| {
        exts.iter()
            .map(|e| if e.is_empty() { d.join(program) } else { d.join(format!("{program}.{e}")) })
            .find(|p| p.is_file())
    })
}

/// Reads "45%", apt's "dlstatus:1:45.2:Downloading" and "pmstatus:name:45.2:Unpacking".
pub fn read_progress(line: &str) -> Option<Progress> {
    let line = line.trim();
    if line.starts_with("Waiting for cache lock") {
        let step = "Waiting for another program that changes your system's packages".into();
        return Some(Progress { step, ..Default::default() });
    }
    if let Some(r) = line.strip_prefix("dlstatus:").or_else(|| line.strip_prefix("pmstatus:")) {
        let mut p = r.splitn(3, ':');
        let (_, pc, step) = (p.next()?, p.next()?, p.next().unwrap_or(""));
        // Downloading is the first half, installing the second.
        let half = pc.parse::<f32>().ok()?.clamp(0.0, 100.0) / 2.0;
        let pc = if line.starts_with("pm") { 50.0 + half } else { half };
        return Some(Progress { percent: Some(pc as u8), step: step.trim().into(), ..Default::default() });
    }
    let text: String =
        line.chars().filter(|c| !c.is_control() && !('\u{2580}'..='\u{259F}').contains(c)).collect();
    let text = text.trim();
    if text.len() < 2 {
        return None;
    }
    let percent = text.find('%').and_then(|i| {
        let d: String =
            text[..i].chars().rev().skip_while(|c| *c == ' ').take_while(|c| c.is_ascii_digit()).collect();
        d.chars().rev().collect::<String>().parse::<u8>().ok().filter(|p| *p <= 100)
    });
    Some(Progress { percent, step: text.chars().take(160).collect(), ..Default::default() })
}

fn collect(r: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let (mut r, mut b) = (r, vec![]);
        let _ = r.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    })
}

/// The command as one line. A whole script is too long to repeat.
fn line(p: &Plan) -> String {
    std::iter::once(&p.program)
        .chain(&p.args)
        .map(|a| if a.len() > 300 { "(script)" } else { a.as_str() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// apt also reports to FluidStore in lines of numbers. People get the words from those.
fn readable(l: &str) -> String {
    if l.starts_with("pmstatus:") || l.starts_with("dlstatus:") {
        return l.splitn(4, ':').nth(3).unwrap_or("").to_string();
    }
    l.to_string()
}

/// The command as the person sees it. Whole scripts are too long to repeat.
fn shown(p: &Plan) -> String {
    let l = p.args.iter().map(|a| if a.contains('\n') { "(script)" } else { a.as_str() });
    std::iter::once(p.program.as_str()).chain(l).collect::<Vec<_>>().join(" ")
}

fn tail(t: &str) -> String {
    let l: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    l[l.len().saturating_sub(25)..].join("\n")
}

fn spawn(mut c: Command) -> Result<Child, Error> {
    c.env("LC_ALL", "C.UTF-8").env("NO_COLOR", "1").stdin(Stdio::null());
    c.spawn().map_err(|e| Error::Failed(e.to_string()))
}

/// Where a change writes its words. On Linux that is a file without a name instead of a pipe: when
/// FluidStore ends early, a package manager can finish its work, where a closed pipe would end it halfway.
fn paper() -> Option<(std::fs::File, std::fs::File)> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if !cfg!(target_os = "linux") {
        return None;
    }
    let name = format!("fluidstore-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
    let p = std::env::temp_dir().join(name);
    let mut o = std::fs::OpenOptions::new();
    o.append(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let w = o.open(&p).ok()?;
    let r = std::fs::File::open(&p);
    let _ = std::fs::remove_file(&p);
    Some((w, r.ok()?))
}

/// Reads such a file while it grows, until the program that writes it has ended.
struct Follow(std::fs::File, std::sync::Arc<AtomicBool>);
impl Read for Follow {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let over = self.1.load(Ordering::Acquire);
            let n = self.0.read(b)?;
            if n > 0 || over {
                return Ok(n);
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}

/// Another program is changing the system's packages. Its own words are about files nobody knows.
fn plain_words(why: String) -> String {
    let w = why.to_lowercase();
    if ["could not get lock", "unable to acquire the dpkg", "unable to lock", "system management is locked"]
        .iter()
        .any(|x| w.contains(x))
    {
        return "Another program is changing your system's packages. Try again when it is done.".into();
    }
    why
}

fn last(text: &str) -> String {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|l| l.len() > 2 && !l.starts_with("pmstatus:") && !l.starts_with("dlstatus:"))
        .unwrap_or("")
        .trim_start_matches("E: ")
        .trim_start_matches("error: ")
        .to_string()
}

/// Terminal colors and cursor moves mean nothing in a window.
pub fn uncolored(t: &str) -> String {
    let (mut out, mut it) = (String::new(), t.chars().peekable());
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            if !c.is_control() || c == '\t' {
                out.push(c);
            }
            continue;
        }
        match it.next() {
            // "ESC [ 1 ; 32 m" ends with a letter.
            Some('[') => while it.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            // "ESC ] 0 ; title BEL"
            Some(']') => while it.next().is_some_and(|c| c != '\u{7}') {},
            _ => {}
        }
    }
    out
}

/// The tool ran, but the system said it needs an administrator.
pub fn refused(why: &str) -> bool {
    let w = why.to_lowercase();
    [
        "with sudo",
        "access denied",
        "permission denied",
        "not allowed for user",
        "eacces",
        "are you root",
        "must be root",
        "not authorized",
        "authentication is required",
    ]
    .iter()
    .any(|x| w.contains(x))
}

fn web_error(e: ureq::Error) -> Error {
    match e {
        ureq::Error::StatusCode(c) => Error::Failed(format!("The website answered with error {c}.")),
        e => {
            // The person sees plain words. The log keeps what really happened.
            log::note(&format!("connection: {e}"));
            match e {
                ureq::Error::Timeout(_) => {
                    Error::Failed("The website took too long to answer. Try again.".into())
                }
                _ => Error::Offline,
            }
        }
    }
}

impl Runner for System {
    fn has(&self, program: &str) -> bool {
        find(program).is_some()
    }

    fn read(&self, plan: &Plan, timeout: Duration) -> Result<String, Error> {
        if !self.has(&plan.program) {
            return Err(Error::Missing(plan.program.clone()));
        }
        let mut c = command(&plan.program);
        c.args(&plan.args).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = spawn(c)?;
        // Both pipes are read on their own threads: a full pipe would otherwise stop the tool.
        let (out, err) = (collect(child.stdout.take().unwrap()), collect(child.stderr.take().unwrap()));
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().map_err(|e| Error::Failed(e.to_string()))? {
                break s;
            }
            if start.elapsed() > timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Failed(format!("{} took too long to answer.", plan.program)));
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
        if status.success() || status.code().is_some_and(|c| plan.ok.contains(&c)) {
            return Ok(out);
        }
        let why = last(&err);
        log::note(&format!("asked: {} -> {status}\n{}\n{}", line(plan), tail(&out), tail(&err)));
        Err(Error::Failed(if why.is_empty() {
            format!("{} stopped with an error.", plan.program)
        } else {
            why
        }))
    }

    fn change(&self, plan: &Plan, tell: Tell, stop: &AtomicBool) -> Result<(), Error> {
        if !self.has(&plan.program) {
            return Err(Error::Missing(plan.program.clone()));
        }
        let mut c = if plan.admin && cfg!(target_os = "linux") && !is_root() {
            if let Some(s) = sudo().filter(|_| self.terminal) {
                let mut c = command(s);
                c.arg(find(&plan.program).unwrap_or_else(|| plan.program.clone().into()));
                c
            } else if !self.has("pkexec") {
                return Err(Error::Missing("pkexec".into()));
            } else {
                let mut c = command("pkexec");
                c.arg(find(&plan.program).unwrap_or_else(|| plan.program.clone().into()));
                c
            }
        } else {
            command(&plan.program)
        };
        c.args(&plan.args);
        let over = std::sync::Arc::new(AtomicBool::new(false));
        let mut child;
        let pipes: [(bool, Box<dyn Read + Send>); 2] = match (paper(), paper()) {
            (Some((out, a)), Some((err, b))) => {
                c.stdout(out).stderr(err);
                child = spawn(c)?;
                [(false, Box::new(Follow(a, over.clone()))), (true, Box::new(Follow(b, over.clone())))]
            }
            _ => {
                c.stdout(Stdio::piped()).stderr(Stdio::piped());
                child = spawn(c)?;
                [
                    (false, Box::new(child.stdout.take().unwrap())),
                    (true, Box::new(child.stderr.take().unwrap())),
                ]
            }
        };
        let (tx, rx) = std::sync::mpsc::channel::<(bool, String)>();
        // Progress bars rewrite their line with a carriage return, so split on that too.
        let readers = pipes.map(|(is_err, mut out)| {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let (mut buf, mut line) = ([0u8; 4096], vec![]);
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    for b in &buf[..n] {
                        if *b == b'\n' || *b == b'\r' {
                            let _ = tx.send((is_err, uncolored(&String::from_utf8_lossy(&line))));
                            line.clear();
                        } else {
                            line.push(*b);
                        }
                    }
                }
                let _ = tx.send((is_err, uncolored(&String::from_utf8_lossy(&line))));
            })
        });
        drop(tx);
        let mut err = String::new();
        tell(Progress { step: String::new(), percent: None, out: format!("$ {}\n", shown(plan)) });
        let (mut said, mut percent) = (String::new(), None);
        let mut kept = std::collections::VecDeque::new();
        log::note(&format!("run: {}", line(plan)));
        let status = loop {
            let mut news = Progress::default();
            while let Ok((is_err, l)) = rx.try_recv() {
                if l.trim().is_empty() {
                    continue;
                }
                news.out.push_str(&readable(&l));
                news.out.push('\n');
                if is_err {
                    err.push_str(&l);
                    err.push('\n');
                } else {
                    said = l.clone();
                    kept.push_back(l.clone());
                    if kept.len() > 25 {
                        kept.pop_front();
                    }
                }
                if let Some(p) = read_progress(&l) {
                    percent = p.percent.or(percent);
                    news.step = p.step;
                }
            }
            if !news.out.is_empty() {
                news.percent = percent;
                tell(news);
            }
            if let Some(s) = child.try_wait().map_err(|e| Error::Failed(e.to_string()))? {
                break s;
            }
            // A change that runs as administrator can't be stopped halfway from here, and shouldn't be.
            if stop.load(Ordering::Relaxed) && !plan.admin {
                let _ = child.kill();
                let _ = child.wait();
                over.store(true, Ordering::Release);
                return Err(Error::Stopped);
            }
            std::thread::sleep(Duration::from_millis(40));
        };
        over.store(true, Ordering::Release);
        // A program left running in the background can hold a pipe open, so don't wait for that forever.
        let end = Instant::now();
        while readers.iter().any(|r| !r.is_finished()) && end.elapsed() < Duration::from_millis(1500) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut rest = String::new();
        while let Ok((is_err, l)) = rx.try_recv() {
            if !l.trim().is_empty() {
                rest.push_str(&readable(&l));
                rest.push('\n');
                percent = read_progress(&l).and_then(|p| p.percent).or(percent);
                if is_err {
                    err.push_str(&l);
                    err.push('\n');
                } else {
                    said = l.clone();
                    kept.push_back(l);
                }
            }
        }
        if !rest.is_empty() {
            tell(Progress { percent, step: String::new(), out: rest });
        }
        let kept: Vec<String> = kept.into_iter().collect();
        log::note(&format!("ended: {status}\n{}\n{}", kept.join("\n"), tail(&err)));
        match status.code() {
            _ if status.success() => Ok(()),
            Some(126 | 127) if plan.admin && !self.terminal && !is_root() && cfg!(target_os = "linux") => {
                Err(Error::Failed("Permission wasn't given, so nothing changed.".into()))
            }
            Some(c) if plan.ok.contains(&c) => Ok(()),
            _ => {
                let why = Some(last(&err)).filter(|w| !w.is_empty()).unwrap_or_else(|| last(&said));
                Err(Error::Failed(if why.is_empty() {
                    format!("{} stopped with an error.", plan.program)
                } else {
                    plain_words(why)
                }))
            }
        }
    }

    fn start(&self, plan: &Plan) -> Result<(), Error> {
        log::note(&format!("start: {}", line(plan)));
        crate::desktop::start(&std::iter::once(&plan.program).chain(&plan.args).cloned().collect::<Vec<_>>())
    }

    fn fetch(&self, url: &str, post: Option<&str>) -> Result<String, Error> {
        let (p, host) = (&*self.polite, polite::host(url));
        let key = post.map_or_else(|| url.to_string(), |b| format!("{url}\n{b}"));
        let old = p.last(&key);
        if let Some(k) = old.as_ref().filter(|k| p.fresh(url, k)) {
            return Ok(k.body.clone());
        }
        let _turn = p.turn(host);
        let token = Some(lock(&self.github).clone()).filter(|t| !t.is_empty() && url.starts_with(GITHUB));
        // An answer from before is better than none while a website wants a break.
        let instead = |s: u64| match &old {
            Some(k) => Ok(k.body.clone()),
            None => Err(polite::busy(host, s, token.is_some())),
        };
        if let Some(s) = p.waits(host) {
            return instead(s);
        }
        let ask = || {
            let mut q = ureq::http::Request::builder().uri(url);
            q = match post {
                Some(_) => q.method("POST").header("content-type", "application/json"),
                None => q.header("accept", "application/json, text/plain, */*"),
            };
            if url.starts_with("https://api.snapcraft.io/") {
                q = q.header("snap-device-series", "16");
            }
            if let Some(t) = &token {
                q = q.header("authorization", format!("Bearer {t}"));
            }
            if let Some(k) = old.as_ref().filter(|k| !k.etag.is_empty()) {
                q = q.header("if-none-match", &k.etag);
            }
            let q = q.body(post.unwrap_or("").to_string())?;
            self.web.run(self.web.configure_request(q).http_status_as_error(false).build())
        };
        for again in [true, false] {
            let mut r = match ask() {
                Ok(r) => r,
                // One short drop shouldn't end anything. Without any network this fails at once anyway.
                Err(e) if again && post.is_none() && !matches!(e, ureq::Error::HostNotFound) => {
                    log::note(&format!("connection: {e}, asking once more"));
                    std::thread::sleep(Duration::from_millis(800));
                    continue;
                }
                Err(e) => return Err(web_error(e)),
            };
            let status = r.status().as_u16();
            let heads = r.headers().clone();
            let head = |k: &str| heads.get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            if let (304, Some(k)) = (status, &old) {
                p.remember(&key, url, &k.etag, &k.body, post.is_none());
                return Ok(k.body.clone());
            }
            let body = r.body_mut().with_config().limit(24 << 20).read_to_string();
            if (200..300).contains(&status) {
                let body = body.map_err(web_error)?;
                p.remember(&key, url, &head("etag"), &body, post.is_none());
                return Ok(body);
            }
            if let Some(s) = polite::pause(status, &head, &body.unwrap_or_default(), polite::now()) {
                if again && s <= 5 {
                    std::thread::sleep(Duration::from_secs(s));
                    continue;
                }
                p.wait_for(host, s);
                return instead(s);
            }
            return Err(match status {
                401 if token.is_some() => {
                    Error::Failed("GitHub didn't accept your token. Check it in Settings, GitHub.".into())
                }
                s => web_error(ureq::Error::StatusCode(s)),
            });
        }
        Err(Error::Offline)
    }

    fn leads_to(&self, url: &str) -> Option<String> {
        let host = polite::host(url);
        let _turn = self.polite.turn(host);
        if self.polite.waits(host).is_some() {
            return None;
        }
        let q = self.web.head(url).config().max_redirects(0).max_redirects_will_error(false);
        let r = q.http_status_as_error(false).build().call().ok()?;
        let head = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        if let Some(s) = polite::pause(r.status().as_u16(), &head, "", polite::now()) {
            self.polite.wait_for(host, s);
        }
        Some(head("location")).filter(|l| r.status().is_redirection() && !l.is_empty())
    }

    fn keep_in(&self, dir: std::path::PathBuf) {
        self.polite.keep_in(dir);
    }

    fn api(&self, method: &str, path: &str, body: Option<&serde_json::Value>) -> Result<Reply, Error> {
        let token = lock(&self.github).clone();
        if token.is_empty() {
            return Err(Error::Failed("Connect GitHub first, in Settings.".into()));
        }
        let host = polite::host(GITHUB);
        let _turn = self.polite.turn(host);
        if let Some(s) = self.polite.waits(host) {
            return Err(polite::busy(host, s, true));
        }
        // GitHub doesn't count a question whose answer is still the same.
        let key = format!("as the person {path}");
        let old = if method == "GET" { self.polite.last(&key) } else { None };
        let mut q = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{GITHUB}{}", path.trim_start_matches('/')))
            .header("accept", "application/vnd.github+json")
            .header("authorization", format!("Bearer {token}"));
        if body.is_some() {
            q = q.header("content-type", "application/json");
        }
        if let Some(k) = &old {
            q = q.header("if-none-match", &k.etag);
        }
        let text = body.map(|b| b.to_string()).unwrap_or_default();
        let q = q.body(text).map_err(|e| Error::Failed(e.to_string()))?;
        let q = self.web.configure_request(q).http_status_as_error(false).build();
        let mut r = self.web.run(q).map_err(web_error)?;
        let scopes = r.headers().get("x-oauth-scopes").and_then(|v| v.to_str().ok()).map(String::from);
        let mut status = r.status().as_u16();
        let heads = r.headers().clone();
        let head = |k: &str| heads.get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let mut t = r.body_mut().with_config().limit(24 << 20).read_to_string().map_err(web_error)?;
        if let Some(s) = polite::pause(status, &head, &t, polite::now()) {
            self.polite.wait_for(host, s);
            return Err(polite::busy(host, s, true));
        }
        match old {
            Some(k) if status == 304 => (status, t) = (200, k.body),
            _ if status == 200 && method == "GET" => {
                self.polite.remember(&key, GITHUB, &head("etag"), &t, false)
            }
            _ => {}
        }
        let body = serde_json::from_str(&t).unwrap_or(serde_json::Value::String(t));
        Ok(Reply { status, body, scopes })
    }

    fn github(&self, token: &str) {
        *lock(&self.github) = token.into();
        self.polite.forgive(polite::host(GITHUB));
    }

    /// A connection that hangs can't be interrupted, so it runs beside this and is left behind on a stop.
    fn download(&self, url: &str, to: &Path, tell: Tell, stop: &AtomicBool) -> Result<String, Error> {
        let _turn = Turn::wait(tell, stop)?;
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let part = to.with_extension(format!("{}-{n}.part", std::process::id()));
        let over = std::sync::Arc::new(AtomicBool::new(false));
        let (say, hear) = std::sync::mpsc::channel();
        let (web, from, file, quit) = (self.web.clone(), url.to_string(), part.clone(), over.clone());
        let work = std::thread::spawn(move || {
            let r = fetch(&web, &from, &file, &mut |p| drop(say.send(p)), &quit);
            if quit.load(Ordering::Relaxed) || r.is_err() {
                let _ = std::fs::remove_file(&file);
            }
            r
        });
        loop {
            if stop.load(Ordering::Relaxed) {
                over.store(true, Ordering::Relaxed);
                return Err(Error::Stopped);
            }
            match hear.recv_timeout(Duration::from_millis(100)) {
                Ok(p) => tell(p),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        let hash = work.join().map_err(|_| Error::Failed("The download broke off.".into()))??;
        std::fs::rename(&part, to).map_err(|e| Error::Failed(format!("The file couldn't be saved: {e}")))?;
        Ok(hash)
    }
}

/// Downloads one file. When the connection drops, it goes on where it stopped instead of giving up.
fn fetch(web: &ureq::Agent, url: &str, to: &Path, tell: Tell, stop: &AtomicBool) -> Result<String, Error> {
    use sha2::{Digest, Sha256};
    let io = |e: std::io::Error| Error::Failed(format!("The file couldn't be saved: {e}"));
    let mut f = std::fs::File::create(to).map_err(io)?;
    let (mut hash, mut done, mut all, mut shown, mut tag) = (Sha256::new(), 0u64, 0u64, 255u8, String::new());
    let from = url.split('?').next().unwrap_or(url);
    tell(Progress { out: format!("Downloading {from}\n"), ..Default::default() });
    let (mut tries, mut buf) = (0u32, vec![0u8; 128 << 10]);
    loop {
        let (before, mut rest) = (done, 0u64);
        let why = 'one: {
            let mut q = web.get(url);
            if done > 0 {
                q = q.header("range", format!("bytes={done}-"));
                if !tag.is_empty() {
                    q = q.header("if-range", &tag);
                }
            }
            let mut r = match q.config().http_status_as_error(false).build().call() {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    let c = r.status().as_u16();
                    let head =
                        |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                    let host = polite::host(url);
                    match polite::pause(c, &head, "", polite::now()) {
                        // A short break is worth waiting for. A long one is said, not waited out.
                        Some(s) if s <= 120 => {
                            rest = s;
                            break 'one polite::busy(host, s, false);
                        }
                        Some(s) => return Err(polite::busy(host, s, false)),
                        None if c >= 500 => break 'one web_error(ureq::Error::StatusCode(c)),
                        None => return Err(web_error(ureq::Error::StatusCode(c))),
                    }
                }
                Err(e) => break 'one web_error(e),
            };
            let head = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            let long = head("content-length").parse::<u64>().unwrap_or(0);
            if done > 0
                && (r.status() != 206 || !head("content-range").starts_with(&format!("bytes {done}-")))
            {
                // It sends everything again, so start again too.
                f.set_len(0).and_then(|_| std::io::Seek::rewind(&mut f)).map_err(io)?;
                (hash, done) = (Sha256::new(), 0);
            }
            all = if long > 0 { done + long } else { 0 };
            tag = Some(head("etag")).filter(|t| !t.starts_with("W/")).unwrap_or_default();
            let mut body = r.body_mut().as_reader();
            loop {
                if stop.load(Ordering::Relaxed) {
                    return Err(Error::Stopped);
                }
                let n = match body.read(&mut buf) {
                    Ok(0) if all > 0 && done < all => break 'one broke("it ended too early"),
                    Ok(0) => {
                        f.sync_all().map_err(io)?;
                        return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect());
                    }
                    Ok(n) => n,
                    Err(e) => break 'one broke(&e.to_string()),
                };
                f.write_all(&buf[..n]).map_err(io)?;
                hash.update(&buf[..n]);
                done += n as u64;
                let pc = (done * 100).checked_div(all).unwrap_or(0).min(100) as u8;
                if pc != shown {
                    shown = pc;
                    tell(Progress {
                        percent: (all > 0).then_some(pc),
                        step: "Downloading".into(),
                        ..Default::default()
                    });
                }
            }
        };
        // Every bit of progress earns new tries. Without any, five are enough.
        tries = if done > before { 1 } else { tries + 1 };
        if tries >= 5 {
            return Err(why);
        }
        tell(Progress {
            percent: (all > 0).then_some(shown),
            step: if rest > 0 {
                "The website wants a short break"
            } else {
                "The connection dropped. Trying again"
            }
            .into(),
            out: if rest > 0 {
                format!("The website wants a break of {rest} s, waiting\n")
            } else {
                format!("The connection dropped after {} MB, trying again\n", done >> 20)
            },
        });
        let until = Instant::now()
            + Duration::from_millis(if cfg!(test) { 5 } else { (1000 << tries).max(rest * 1000) });
        while Instant::now() < until {
            if stop.load(Ordering::Relaxed) {
                return Err(Error::Stopped);
            }
            std::thread::sleep(Duration::from_millis(50).min(until - Instant::now().min(until)));
        }
    }
}

fn broke(why: &str) -> Error {
    log::note(&format!("download broke off: {why}"));
    Error::Failed("The connection dropped several times during the download. Try again.".into())
}

/// Three downloads at a time. More of them only take the connection away from each other.
struct Turn;
static TURNS: std::sync::Mutex<u32> = std::sync::Mutex::new(0);
impl Turn {
    fn wait(tell: Tell, stop: &AtomicBool) -> Result<Turn, Error> {
        let mut told = false;
        loop {
            {
                let mut n = TURNS.lock().unwrap_or_else(|e| e.into_inner());
                if *n < 3 {
                    *n += 1;
                    return Ok(Turn);
                }
            }
            if !std::mem::replace(&mut told, true) {
                tell(Progress { step: "Waiting for the other downloads".into(), ..Default::default() });
            }
            if stop.load(Ordering::Relaxed) {
                return Err(Error::Stopped);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        *TURNS.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
    }
}

pub fn is_root() -> bool {
    #[cfg(target_os = "linux")]
    return std::fs::read_to_string("/proc/self/status")
        .is_ok_and(|s| s.lines().any(|l| l.starts_with("Uid:\t0\t")));
    #[cfg(not(target_os = "linux"))]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_progress_from_many_tools() {
        for (l, pc) in [
            ("dlstatus:1:50.0:Retrieving file 1 of 1", Some(25)),
            ("pmstatus:pigment:50.0:Unpacking pigment", Some(75)),
            ("Installing 1/2… 45%", Some(45)),
            ("  ██████▒▒▒▒  12 %", Some(12)),
            ("Reading package lists...", None),
            ("999% weird", None),
        ] {
            assert_eq!(read_progress(l).unwrap().percent, pc, "{l}");
        }
        assert!(read_progress("  ").is_none());
        assert_eq!(
            read_progress("pmstatus:pigment:50.0:Unpacking pigment").unwrap().step,
            "Unpacking pigment"
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_change_outlives_the_window_and_says_everything() {
        let plan = |s: &str| Plan::new("sh", &["-c", s]);
        let (run, mut out) = (System::default(), String::new());
        run.change(
            &plan("echo one; sleep 0.2; echo two >&2; printf three; readlink /proc/$$/fd/1"),
            &mut |p| out.push_str(&p.out),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(["one", "two", "three"].iter().all(|w| out.contains(w)), "{out}");
        assert!(out.contains("(deleted)") && !out.contains("pipe:"), "{out}");
        let e = run.change(
            &plan("echo 'E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 1 (apt-get)' >&2; exit 100"),
            &mut |_| {},
            &AtomicBool::new(false),
        );
        assert!(e.unwrap_err().to_string().starts_with("Another program is changing"));
        let l = "Waiting for cache lock: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 7 (apt-get)... 3s";
        assert!(read_progress(l).unwrap().step.starts_with("Waiting for another program"));
    }

    #[test]
    fn keeps_its_own_folders_out_of_other_programs() {
        assert_eq!(without("/tmp/.mount_x/usr/lib:/usr/lib", "/tmp/.mount_x").as_deref(), Some("/usr/lib"));
        assert_eq!(without("/tmp/.mount_x/usr/lib", "/tmp/.mount_x").as_deref(), Some(""));
        assert_eq!(without("/usr/lib", "/tmp/.mount_x"), None);
    }

    #[test]
    fn output_is_plain_and_refusals_are_noticed() {
        assert_eq!(uncolored("\u{1b}[1;32mDone\u{1b}[0m 5%\u{1b}]0;title\u{7}!"), "Done 5%!");
        assert!(refused("error: access denied (try with sudo)") && !refused("there is no such app"));
    }

    /// A server that hangs up in the middle, twice, and then sends the rest.
    #[test]
    fn a_dropped_download_goes_on_where_it_stopped() {
        use std::net::TcpListener;
        let data: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
        for ranges in [true, false] {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let (at, d) = (format!("http://{}/file", l.local_addr().unwrap()), data.clone());
            let served = std::thread::spawn(move || {
                let mut asked = vec![];
                for n in 0..3 {
                    let (mut c, _) = l.accept().unwrap();
                    let (mut q, mut b) = (String::new(), [0u8; 1]);
                    while !q.ends_with("\r\n\r\n") && c.read(&mut b).unwrap() > 0 {
                        q.push(b[0] as char);
                    }
                    let from = q
                        .to_lowercase()
                        .split("range: bytes=")
                        .nth(1)
                        .map_or(0, |x| x.split('-').next().unwrap().parse::<usize>().unwrap());
                    asked.push(from);
                    let start = if ranges { from } else { 0 };
                    let head = if start > 0 {
                        format!(
                            "206 Partial Content\r\nContent-Range: bytes {start}-{}/{}",
                            d.len() - 1,
                            d.len()
                        )
                    } else {
                        "200 OK".into()
                    };
                    let rest = &d[start..];
                    let _ = write!(
                        c,
                        "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        rest.len()
                    );
                    let _ = c.write_all(if n < 2 { &rest[..100_000] } else { rest });
                }
                asked
            });
            let to = std::env::temp_dir().join(format!("fluidstore-drop-{}-{ranges}", std::process::id()));
            let web = ureq::Agent::new_with_defaults();
            let got = fetch(&web, &at, &to, &mut |_| {}, &AtomicBool::new(false)).unwrap();
            use sha2::Digest;
            let want: String = sha2::Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!((got, std::fs::read(&to).unwrap() == data), (want, true));
            assert_eq!(
                served.join().unwrap(),
                if ranges { [0, 100_000, 200_000] } else { [0, 100_000, 100_000] }
            );
            let _ = std::fs::remove_file(&to);
        }
    }

    #[test]
    fn only_three_downloads_at_a_time() {
        let go = AtomicBool::new(false);
        let l: Vec<Turn> = (0..3).map(|_| Turn::wait(&mut |_| {}, &go).unwrap()).collect();
        let mut said = String::new();
        assert!(matches!(Turn::wait(&mut |p| said = p.step, &AtomicBool::new(true)), Err(Error::Stopped)));
        assert_eq!(said, "Waiting for the other downloads");
        drop(l);
        assert!(Turn::wait(&mut |_| {}, &go).is_ok());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn runs_reports_and_stops() {
        let s = System::default();
        let mut seen = vec![];
        s.change(
            &Plan::new("sh", &["-c", "echo 'Fetching 40%'; echo done"]),
            &mut |p| seen.push(p),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(seen.iter().any(|p| p.percent == Some(40)));
        let all: String = seen.iter().map(|p| p.out.as_str()).collect();
        assert!(all.starts_with("$ sh -c") && all.ends_with("Fetching 40%\ndone\n"), "{all}");
        let e = s.change(
            &Plan::new("sh", &["-c", "echo 'error: no such app' >&2; exit 3"]),
            &mut |_| {},
            &AtomicBool::new(false),
        );
        assert_eq!(e, Err(Error::Failed("no such app".into())));
        let t = Instant::now();
        assert_eq!(
            s.change(&Plan::new("sleep", &["9"]), &mut |_| {}, &AtomicBool::new(true)),
            Err(Error::Stopped)
        );
        assert!(t.elapsed().as_secs() < 3);
        assert!(matches!(
            s.read(&Plan::new("sleep", &["9"]), Duration::from_millis(80)),
            Err(Error::Failed(_))
        ));
    }
}
