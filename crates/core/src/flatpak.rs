//! Flatpak extras: permissions people can switch, and remotes.
use crate::source::{check_id, Error, Plan};
use serde_json::{json, Value};

/// Key, the words that mean "on", and how to switch it.
type Perm =
    (&'static str, &'static str, &'static [&'static str], &'static [&'static str], &'static [&'static str]);
const PERMS: &[Perm] = &[
    ("network", "shared", &["network"], &["--share=network"], &["--unshare=network"]),
    (
        "files",
        "filesystems",
        &["home", "host"],
        &["--filesystem=home"],
        &["--nofilesystem=home", "--nofilesystem=host"],
    ),
    ("sound", "sockets", &["pulseaudio"], &["--socket=pulseaudio"], &["--nosocket=pulseaudio"]),
    ("devices", "devices", &["all"], &["--device=all"], &["--nodevice=all"]),
    ("graphics", "devices", &["dri", "all"], &["--device=dri"], &["--nodevice=dri"]),
    ("bluetooth", "features", &["bluetooth"], &["--allow=bluetooth"], &["--disallow=bluetooth"]),
];

pub fn show(id: &str) -> Result<Plan, Error> {
    Ok(Plan::new("flatpak", &["info", "--show-permissions", check_id(id)?]))
}

pub fn read(out: &str) -> Value {
    let ctx: Vec<&str> = out
        .lines()
        .skip_while(|l| l.trim() != "[Context]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .collect();
    let on = |k: &str, w: &[&str]| {
        let l = ctx.iter().filter_map(|l| l.split_once('=')).find(|x| x.0 == k).map_or("", |x| x.1);
        // "!home" takes it away; "home:ro" still reads it.
        l.split(';').any(|x| w.contains(&x.split(':').next().unwrap_or("")))
    };
    json!(PERMS.iter().map(|(n, k, w, ..)| json!({ "key": n, "on": on(k, w) })).collect::<Vec<_>>())
}

pub fn set(id: &str, key: &str, on: bool) -> Result<Plan, Error> {
    let p = PERMS.iter().find(|p| p.0 == key).ok_or(Error::Unsupported)?;
    let mut a = vec!["override", "--user"];
    a.extend(if on { p.3 } else { p.4 });
    a.push(check_id(id)?);
    Ok(Plan::new("flatpak", &a))
}

pub fn reset(id: &str) -> Result<Plan, Error> {
    Ok(Plan::new("flatpak", &["override", "--user", "--reset", check_id(id)?]))
}

/// Which build of an app is installed, as Flatpak names it.
pub fn commit(id: &str) -> Result<Plan, Error> {
    Ok(Plan::new("flatpak", &["info", "--show-commit", check_id(id)?]))
}

pub fn build_ok(b: &str) -> bool {
    b.len() == 64 && b.chars().all(|c| c.is_ascii_hexdigit())
}

/// Moves an installed app to one exact build. Flathub keeps the last few.
pub fn exact(id: &str, build: &str) -> Result<Plan, Error> {
    if !build_ok(build) {
        return Err(Error::Failed(
            "The list doesn't say which build this was, so only the newest version is here.".into(),
        ));
    }
    Ok(Plan::new(
        "flatpak",
        &["update", "-y", "--noninteractive", &format!("--commit={build}"), check_id(id)?],
    ))
}

pub fn remotes() -> Plan {
    Plan::new("flatpak", &["remotes", "--columns=name,title,url,options"])
}

/// Gets the list of a remote, so its apps can be found. Flatpak doesn't do that when one is added.
pub fn fetch_list(name: &str) -> Result<Plan, Error> {
    Ok(Plan::new("flatpak", &["update", "--appstream", "-y", "--noninteractive", check_id(name)?]))
}

/// Everything one remote offers, in the same columns as a search.
pub fn offers(name: &str) -> Result<Plan, Error> {
    Ok(Plan::new(
        "flatpak",
        &["remote-ls", "--app", "--columns=application,name,version,origin,description", check_id(name)?],
    ))
}

pub fn read_remotes(out: &str) -> Value {
    json!(out
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() >= 3).then(|| json!({ "name": c[0], "title": if c[1].is_empty() || c[1] == "-" { c[0] } else { c[1] }, "url": c[2], "user": c.get(3).is_some_and(|o| o.contains("user")) }))
        })
        .collect::<Vec<_>>())
}

pub fn add_remote(name: &str, url: &str) -> Result<Plan, Error> {
    let ok = url.starts_with("https://") && !url.contains(char::is_whitespace) && url.len() < 500;
    if !ok {
        return Err(Error::Failed("The address has to start with https://".into()));
    }
    Ok(Plan::new("flatpak", &["remote-add", "--if-not-exists", check_id(name)?, url]))
}

pub fn remove_remote(name: &str, user: bool) -> Result<Plan, Error> {
    Ok(Plan::new("flatpak", &["remote-delete", if user { "--user" } else { "--system" }, check_id(name)?]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_switches_permissions() {
        let v = read("[Context]\nshared=network;ipc;\nsockets=x11;!pulseaudio;\nfilesystems=home:ro;xdg-run/x;\ndevices=dri;\n\n[Session Bus Policy]\nshared=x\n");
        let on =
            |k: &str| v.as_array().unwrap().iter().find(|p| p["key"] == k).unwrap()["on"].as_bool().unwrap();
        assert!(on("network") && on("files") && on("graphics") && !on("sound") && !on("devices"));
        assert_eq!(
            set("org.example.P", "files", false).unwrap().args,
            ["override", "--user", "--nofilesystem=home", "--nofilesystem=host", "org.example.P"]
        );
        assert!(set("org.example.P", "everything", true).is_err() && set("--x", "files", true).is_err());
        assert!(
            add_remote("x", "http://example.org").is_err()
                && add_remote("--x", "https://example.org").is_err()
        );
        assert_eq!(
            read_remotes("flathub\tFlathub\thttps://dl.flathub.org/repo/\tsystem\n")[0]["title"],
            "Flathub"
        );
    }
}
