use crate::source::{Error, Plan};
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Runs plans. Tests use a fake one, so they never touch the computer's packages.
pub trait Runner: Send + Sync {
    fn has(&self, program: &str) -> bool;
    fn read(&self, plan: &Plan, timeout: Duration) -> Result<String, Error>;
    /// Runs a change, with the system's permission prompt when it needs one.
    fn change(&self, plan: &Plan) -> Result<(), Error>;
}

pub struct System;

fn command(program: &str) -> Command {
    // On Windows many tools are .cmd shims, which only cmd.exe can start.
    #[cfg(windows)]
    if let Some(p) = find(program).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd"))) {
        return Command::new(p);
    }
    Command::new(program)
}

fn find(program: &str) -> Option<std::path::PathBuf> {
    let exts: &[&str] = if cfg!(windows) { &["exe", "cmd", "bat"] } else { &[""] };
    std::env::split_paths(&std::env::var_os("PATH")?).find_map(|d| {
        exts.iter()
            .map(|e| if e.is_empty() { d.join(program) } else { d.join(program).with_extension(e) })
            .find(|p| p.is_file())
    })
}

impl Runner for System {
    fn has(&self, program: &str) -> bool {
        find(program).is_some()
    }

    fn read(&self, plan: &Plan, timeout: Duration) -> Result<String, Error> {
        if !self.has(&plan.program) {
            return Err(Error::Missing(plan.program.clone()));
        }
        let mut child = command(&plan.program)
            .args(&plan.args)
            .env("LC_ALL", "C.UTF-8")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::Failed(e.to_string()))?;
        // Read both pipes on their own threads: a full pipe would otherwise stop the tool.
        let pipe = |r: Option<Box<dyn Read + Send>>| {
            std::thread::spawn(move || {
                let mut b = vec![];
                if let Some(mut r) = r {
                    let _ = r.read_to_end(&mut b);
                }
                String::from_utf8_lossy(&b).into_owned()
            })
        };
        let out = pipe(child.stdout.take().map(|r| Box::new(r) as _));
        let err = pipe(child.stderr.take().map(|r| Box::new(r) as _));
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
        let why = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
        Err(Error::Failed(if why.is_empty() {
            format!("{} stopped with an error.", plan.program)
        } else {
            why
        }))
    }

    fn change(&self, plan: &Plan) -> Result<(), Error> {
        if !self.has(&plan.program) {
            return Err(Error::Missing(plan.program.clone()));
        }
        let mut c = if plan.admin && cfg!(target_os = "linux") {
            if !self.has("pkexec") {
                return Err(Error::Missing("pkexec".into()));
            }
            let mut c = Command::new("pkexec");
            c.arg(find(&plan.program).unwrap_or_else(|| plan.program.clone().into()));
            c
        } else {
            command(&plan.program)
        };
        let s = c.args(&plan.args).stdin(Stdio::null()).status().map_err(|e| Error::Failed(e.to_string()))?;
        match s.code() {
            _ if s.success() => Ok(()),
            Some(126) if plan.admin => {
                Err(Error::Failed("Permission wasn't given, so nothing changed.".into()))
            }
            _ => Err(Error::Failed(format!("{} stopped with an error.", plan.program))),
        }
    }
}
