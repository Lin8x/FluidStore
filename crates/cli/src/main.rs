use fluidstore_core::app::App;
use serde_json::{json, Value};

const HELP: &str = "FluidStore: every app source from one place

  fluidstore sources                      What this device can use
  fluidstore search <words>               Look in every source
  fluidstore installed                    Everything installed
  fluidstore updates                      Everything that can be updated
  fluidstore info <source> <id>           What a source says about one app
  fluidstore fluid                        The Fluid apps, and which have updates
  fluidstore open <source> <id>           Open an app
  fluidstore install <source> <id> [remote]   Sources include fluid, and link for a GitHub project
  fluidstore update <source> <id>
  fluidstore update-all <source>
  fluidstore remove <source> <id> [--purge]
  fluidstore refresh <source>             Get the newest package list
  fluidstore hold | unhold <source> <id>  Keep an app on its version
  fluidstore perms <flatpak id>           What a Flatpak may reach
  fluidstore perm <flatpak id> <name> on|off
  fluidstore remote <name> <address>      Add a Flatpak remote

  --yes       Do it. Without this, changes only show the command they would run.
  --json      Print the full answer as JSON.
  --only a,b  Only ask these sources.";

fn main() {
    let (mut words, mut flags, mut only) = (vec![], vec![], None);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--only" => only = it.next(),
            f if f.starts_with("--") => flags.push(a),
            _ => words.push(a),
        }
    }
    let has = |f: &str| flags.iter().any(|x| x == f);
    let w = |i: usize| words.get(i).cloned().unwrap_or_default();
    let mut args = json!({ "q": words.get(1..).unwrap_or(&[]).join(" "), "source": w(1), "action": w(0), "id": w(2), "origin": w(3), "purge": has("--purge") });
    if let Some(o) = only {
        args["only"] = json!(o.split(',').collect::<Vec<_>>());
    }
    let cmd = match w(0).as_str() {
        "" | "help" => return println!("{HELP}"),
        "install" | "update" | "update-all" | "remove" | "refresh" => {
            if has("--yes") { "run" } else { "plan" }.to_string()
        }
        "info" => "details".into(),
        "perms" => {
            args["id"] = json!(w(1));
            "perms".into()
        }
        c @ ("hold" | "unhold" | "perm" | "remote") => {
            if !has("--yes") {
                return println!("This changes something. Add --yes to do it.");
            }
            match c {
                "perm" => {
                    args = json!({ "id": w(1), "key": w(2), "on": w(3) == "on" });
                    "set_perm".into()
                }
                "remote" => {
                    args = json!({ "name": w(1), "url": w(2) });
                    "add_remote".into()
                }
                _ => {
                    args["on"] = json!(c == "hold");
                    "hold".into()
                }
            }
        }
        c => c.to_string(),
    };
    // Where it remembers things. Without this it starts fresh every time.
    let app =
        App::new(std::env::var_os("FLUIDSTORE_DATA").map(|d| std::path::PathBuf::from(d).join("store.json")));
    let done = if cmd == "run" {
        app.job(&args, &mut |p| {
            if let Some(n) = p.percent {
                eprint!("\r{n:>3}%  {:<60.60}", p.step);
            }
        })
    } else if cmd == "plan"
        && (["fluid", "link", "web", "kde", "gnome"].contains(&w(1).as_str())
            || fluidstore_core::fdroid::is(&w(1)))
    {
        return println!(
            "This would {} {} straight from where it is published.\nAdd --yes to do it.",
            w(0),
            w(2)
        );
    } else {
        app.call(&cmd, &args)
    };
    match done {
        Ok(v) if has("--json") => println!("{v:#}"),
        Ok(v) => show(&cmd, &v),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

fn show(cmd: &str, v: &Value) {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    match cmd {
        "sources" => list(v).iter().for_each(|x| {
            println!(
                "{:<9} {:<14} {}",
                s(x, "id"),
                s(x, "name"),
                if x["ready"] == true { "ready" } else { "not on this device" }
            )
        }),
        "search" => {
            for r in list(&v["results"]).iter().take(40) {
                let from: Vec<String> =
                    list(&r["from"]).iter().map(|p| format!("{} {}", s(p, "source"), s(p, "id"))).collect();
                println!("{}\n    {}\n    {}", s(r, "name"), s(r, "summary"), from.join(", "));
            }
            println!("{} results", list(&v["results"]).len());
        }
        "installed" | "updates" => {
            for p in list(&v["packages"]) {
                let to = if s(&p, "new_version").is_empty() {
                    String::new()
                } else {
                    format!(" -> {}", s(&p, "new_version"))
                };
                println!("{:<8} {:<40} {}{to}", s(&p, "source"), s(&p, "id"), s(&p, "version"));
            }
            println!("{} in all", list(&v["packages"]).len());
        }
        "fluid" => list(v).iter().for_each(|x| {
            let state = if x["update"] == true {
                "update ready"
            } else if x["installed"] == true {
                "installed"
            } else {
                "not installed"
            };
            println!(
                "{:<18} {:<14} here {:<8} newest {:<8} {}",
                s(&x["app"], "name"),
                state,
                s(&x["app"], "version"),
                s(&x["app"], "new_version"),
                s(&x["file"], "name")
            );
        }),
        "plan" => {
            let args: Vec<String> =
                list(&v["args"]).iter().filter_map(|a| a.as_str().map(String::from)).collect();
            println!(
                "This would run{}:\n  {} {}\nAdd --yes to do it.",
                if v["admin"] == true { ", after asking for permission" } else { "" },
                s(v, "program"),
                args.join(" ")
            );
        }
        _ => println!("Done."),
    }
    for p in list(&v["problems"]) {
        eprintln!("{} didn't answer: {}", s(&p, "name"), s(&p, "why"));
    }
}
