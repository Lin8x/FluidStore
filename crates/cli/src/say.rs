//! What the terminal shows: colors, columns, questions and progress. All of it plain when the output
//! goes to a file or another program.
use fluidstore_core::run::Progress;
use std::io::{BufRead, IsTerminal, Write};

pub fn colors() -> bool {
    std::io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").as_deref() != Ok("dumb")
}
/// Someone is there to answer.
pub fn asks() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}
fn paint(code: &str, t: &str) -> String {
    if colors() {
        format!("\x1b[{code}m{t}\x1b[0m")
    } else {
        t.into()
    }
}
pub fn bold(t: &str) -> String {
    paint("1", t)
}
pub fn dim(t: &str) -> String {
    paint("2", t)
}
pub fn good(t: &str) -> String {
    paint("32", t)
}
pub fn warn(t: &str) -> String {
    paint("33", t)
}
pub fn bad(t: &str) -> String {
    paint("31", t)
}

/// Cuts to `n` characters and fills up to it.
pub fn fit(t: &str, n: usize) -> String {
    let len = t.chars().count();
    if len > n {
        t.chars().take(n.saturating_sub(1)).chain(['…']).collect()
    } else {
        format!("{t}{}", " ".repeat(n - len))
    }
}

/// Rows with columns as wide as their longest entry, up to the limits given.
pub fn table(rows: &[Vec<String>], most: &[usize]) {
    let wide = |i: usize| {
        rows.iter().filter_map(|r| r.get(i)).map(|c| c.chars().count()).max().unwrap_or(0).min(most[i])
    };
    let w: Vec<usize> = (0..most.len()).map(wide).collect();
    let mut out = String::new();
    for r in rows {
        let l: Vec<String> = r
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let last = i + 1 == r.len();
                let c = if last { fit(c, most[i]).trim_end().to_string() } else { fit(c, w[i]) };
                if i == 0 {
                    bold(&c)
                } else if last {
                    dim(&c)
                } else {
                    c
                }
            })
            .collect();
        out.push_str(l.join("  ").trim_end());
        out.push('\n');
    }
    // A closed pipe, as in "| head", is no reason to complain.
    let _ = std::io::stdout().write_all(out.as_bytes());
}

fn line() -> String {
    let mut s = String::new();
    let _ = std::io::stdin().lock().read_line(&mut s);
    s.trim().to_lowercase()
}

pub fn yes(question: &str) -> bool {
    eprint!("{question} [Y/n] ");
    let _ = std::io::stderr().flush();
    let mut s = String::new();
    // Ctrl-D means no.
    if std::io::stdin().lock().read_line(&mut s).unwrap_or(0) == 0 {
        eprintln!();
        return false;
    }
    matches!(s.trim().to_lowercase().as_str(), "" | "y" | "yes")
}

/// A number from 1 to `n`, or nothing.
pub fn choose(question: &str, n: usize) -> Option<usize> {
    eprint!("{question} [1-{n}, Enter for 1, q to stop] ");
    let _ = std::io::stderr().flush();
    match line().as_str() {
        "" => Some(0),
        t => t.parse::<usize>().ok().filter(|x| (1..=n).contains(x)).map(|x| x - 1),
    }
}

/// One line that moves while a change runs, or everything the tool prints with --verbose.
pub struct Bar {
    name: String,
    verbose: bool,
    live: bool,
    last: Option<u8>,
    step: String,
}
impl Bar {
    pub fn new(name: &str, verbose: bool) -> Self {
        let live = !verbose && std::io::stderr().is_terminal();
        Bar { name: name.into(), verbose, live, last: None, step: String::new() }
    }
    pub fn tell(&mut self, p: Progress) {
        if self.verbose {
            eprint!("{}", p.out);
            return;
        }
        if !self.live {
            return;
        }
        self.last = p.percent.or(self.last);
        if !p.step.is_empty() {
            self.step = p.step;
        }
        let bar = match self.last {
            Some(n) => {
                let full = n as usize / 5;
                format!("{}{} {n:>3}%", "█".repeat(full), "░".repeat(20 - full))
            }
            None => format!("{} ...%", "░".repeat(20)),
        };
        eprint!("\r\x1b[K{}  {bar}  {}", fit(&self.name, 22), dim(&fit(&self.step, 40)));
    }
    pub fn end(&self, r: Result<&str, &str>) {
        if self.live {
            eprint!("\r\x1b[K");
        }
        match r {
            Ok(t) => eprintln!(
                "{} {}{}",
                good("✓"),
                self.name,
                if t.is_empty() { String::new() } else { dim(&format!("  {t}")) }
            ),
            Err(e) => eprintln!("{} {}: {e}", bad("✗"), self.name),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn columns_line_up() {
        assert_eq!(super::fit("abc", 5), "abc  ");
        assert_eq!(super::fit("abcdef", 4), "abc…");
        assert_eq!(super::fit("é中", 3).chars().count(), 3);
    }
}
