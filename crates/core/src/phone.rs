//! FluidStore on an Android phone, tablet or TV. Android itself installs, removes and lists apps; the
//! app crate reaches it through a small Kotlin plugin and hands it in here as a [`Phone`].
use crate::fdroid::{self, Apk};
use crate::source::{Error, Package};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::AtomicBool;

/// An app Android has.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub number: u64,
    /// SHA-256 of the certificate it is signed with. Only the same one can update it.
    pub signer: String,
    pub system: bool,
    /// The package that installed it. Empty when Android doesn't say.
    pub from: String,
    /// Has something to open.
    pub opens: bool,
    /// The Android version it was made for, such as 35.
    pub target: u32,
    /// The permissions it asks for, and the ones it has.
    pub asks: Vec<String>,
    pub granted: Vec<String>,
}

/// A web app that is an app of its own.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Site {
    /// Its package name.
    pub id: String,
    pub url: String,
    pub name: String,
    /// Which make of the small app it is.
    pub number: u64,
    /// The browser it was made for, as a package name. Empty follows the phone's default browser.
    #[serde(default)]
    pub browser: String,
    /// A browser made this app, not FluidStore. Such a window has no bar.
    #[serde(default)]
    pub full: bool,
}

/// A browser on this phone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Browser {
    pub id: String,
    pub name: String,
}

/// The newest one, the same as `versionCode` in plugins/phone/site/AndroidManifest.xml. 2 has the logo in
/// front, where home screens with dark icons look for it.
pub const SITE: u64 = 2;

/// What Android says about web apps.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sites {
    /// The browser they open in. Empty when there is none.
    pub browser: String,
    /// All of them, the phone's default one first.
    pub browsers: Vec<Browser>,
    pub apps: Vec<Site>,
    /// The addresses that only have an icon on the home screen, which belongs to FluidStore.
    pub pinned: Vec<String>,
    /// Whether this home screen takes icons. A television's may not.
    pub icons: bool,
}

/// Browsers give their web apps the address the site itself asks for, often with a longer end. This finds the
/// address FluidStore knows the same site by.
pub fn tidy(mut s: Sites, saved: &Value) -> Sites {
    let own = saved.as_array().into_iter().flatten().filter_map(|x| x["web"].as_str());
    let all: Vec<&str> = crate::web::sites().iter().map(|x| x.url.as_str()).chain(own).collect();
    for a in s.apps.iter_mut().filter(|a| a.full) {
        let u = a.url.split(['?', '#']).next().unwrap_or("").to_string();
        let same: Vec<&str> =
            all.iter().copied().filter(|k| crate::web::host(k) == crate::web::host(&u)).collect();
        let best = same.iter().filter(|k| u.starts_with(**k)).max_by_key(|k| k.len());
        a.url = match best.or(same.first().filter(|_| same.len() == 1)) {
            Some(k) => k.to_string(),
            None => crate::web::check(&u).unwrap_or_default(),
        };
    }
    s.apps.retain(|a| !a.url.is_empty());
    s
}

/// Web apps: the ones Android has as apps, and the ones with only an icon, unless someone dragged it away.
pub fn web(s: &Sites, saved: &Value) -> Vec<Package> {
    let once = s.apps.iter().enumerate().filter(|(i, a)| !s.apps[..*i].iter().any(|b| b.url == a.url));
    let apps = once.map(|(_, a)| crate::web::added(&a.url, &a.name, String::new()));
    apps.chain(icons(s, saved)).collect()
}

fn icons(s: &Sites, saved: &Value) -> Vec<Package> {
    let l = saved.as_array().into_iter().flatten();
    l.filter_map(|x| Some((x["web"].as_str()?, x["name"].as_str()?, x["pinned"] == true)))
        .filter(|(u, ..)| !s.apps.iter().any(|a| a.url == *u))
        .filter(|(u, _, pinned)| !pinned || s.pinned.iter().any(|p| p == u))
        .map(|(u, n, _)| crate::web::added(u, n, String::new()))
        .collect()
}

/// Web apps made by an older FluidStore, and the ones that are still only an icon and can become apps, except
/// where Android refused that.
pub fn web_updates(s: &Sites, saved: &Value) -> Vec<Package> {
    let kept = |u: &str| saved.as_array().into_iter().flatten().any(|x| x["web"] == u && x["kept"] == true);
    let l = icons(s, saved).into_iter().filter(|p| !kept(&p.id));
    let l = l.map(|p| Package { version: "Icon".into(), new_version: "its own app".into(), ..p });
    let old = s.apps.iter().filter(|a| !a.full && a.number < SITE).map(|a| Package {
        version: a.number.to_string(),
        new_version: SITE.to_string(),
        ..crate::web::added(&a.url, &a.name, String::new())
    });
    l.chain(old).collect()
}

pub trait Phone: Send + Sync {
    fn sites(&self) -> Result<Sites, Error>;
    /// Makes an app for a website and lets Android install it. `icon` is a PNG as a data: address, `browser`
    /// the one that runs it, or empty for the phone's default one.
    fn make(&self, url: &str, name: &str, icon: &str, browser: &str, stop: &AtomicBool) -> Result<(), Error>;
    /// Opens a page in one browser, as a normal page with its menu.
    fn visit(&self, url: &str, browser: &str) -> Result<(), Error>;
    /// Asks the person to put a web app on the home screen. `icon` is a PNG as a data: address.
    fn pin(&self, url: &str, name: &str, icon: &str, stop: &AtomicBool) -> Result<(), Error>;
    /// Switches a web app's icon off. Says whether there was one: only the person can drag it away.
    fn unpin(&self, url: &str) -> Result<bool, Error>;
    /// Opens a web app in a window of its own.
    fn site(&self, url: &str, name: &str) -> Result<(), Error>;
    /// Android's own version, such as 34.
    fn sdk(&self) -> u32;
    fn list(&self) -> Result<Vec<Installed>, Error>;
    /// Whether the person lets FluidStore install apps. Android has a switch for that.
    fn allowed(&self) -> bool;
    /// Opens that switch and waits until the person comes back. Says whether it is on now.
    fn allow(&self) -> Result<bool, Error>;
    /// Hands a file to Android and waits until it is installed, or until `stop`. Returns the app's id.
    fn install(&self, file: &Path, stop: &AtomicBool) -> Result<String, Error>;
    fn remove(&self, id: &str, stop: &AtomicBool) -> Result<(), Error>;
    fn open(&self, id: &str) -> Result<(), Error>;
    /// Opens Android's own page about an app, where its permissions are switched.
    fn page(&self, id: &str) -> Result<(), Error>;
    /// Opens a market: or https: address in whatever app takes it.
    fn view(&self, url: &str) -> Result<(), Error>;
}

/// The package names the Fluid apps have on Android.
pub fn fluid(id: &str) -> Option<&'static str> {
    Some(match id {
        "fluidstore" => "io.github.lin8x.fluidstore",
        "fluidmusic" => "io.github.lin8x.fluidmusic",
        "fluidnettest" => "io.github.lin8x.fluidnettest",
        "fluidbudgeting" => "io.github.lin8x.fluidbudgeting",
        "fluidmessages" => "org.fluidmessages",
        "fluidlibrary" => "io.github.lin8x.fluidlibrary",
        "fluidgallery" => "io.github.lin8x.fluidgallery",
        "fluidfiles" => "io.github.lin8x.fluidtransfer",
        "fluidlink" => "io.github.lin8x.fluidlink",
        "fluidcamera" => "io.github.lin8x.fluidcamera",
        "fluidtv" => "io.github.lin8x.fluidtv",
        "fluidlauncher" => "io.github.lin8x.fluidlauncher",
        "openpacketlab" => "io.github.lin8x.openpacketlab",
        "opendirectory" => "io.github.lin8x.OpenDirectory",
        "fashionablyquick" => "io.github.lin8x.fashionablyquick",
        _ => return crate::fluid::later_package(id),
    })
}

fn is_fluid(pkg: &str) -> bool {
    crate::fluid::all().iter().filter_map(|a| fluid(a.id)).chain(fluid("fluidstore")).any(|p| p == pkg)
}

/// The project an app was installed from, when it came from a link.
fn link<'a>(saved: &'a Value, pkg: &str) -> Option<&'a str> {
    saved.as_array()?.iter().find(|x| x["pkg"] == pkg)?["repo"].as_str()
}

/// Which catalog entry can update this app: the same id, signed by the same maker.
fn twin<'a>(p: &Installed, apps: &'a [Apk]) -> Option<&'a Apk> {
    apps.iter()
        .filter(|a| a.id == p.id && !a.signer.is_empty() && a.signer == p.signer)
        .max_by_key(|a| a.number)
}

/// Where an app that FluidStore can't manage came from, in words. Empty when nobody knows.
pub fn origin(p: &Installed) -> &'static str {
    match p.from.as_str() {
        "com.android.vending" => "Google Play",
        "com.aurora.store" => "Aurora Store",
        "app.accrescent.client" => "Accrescent",
        "app.grapheneos.apps" => "GrapheneOS",
        "dev.imranr.obtainium" | "dev.imranr.obtainium.fdroid" => "Obtainium",
        "org.fdroid.fdroid" | "org.fdroid.basic" => "F-Droid",
        "com.sec.android.app.samsungapps" => "Galaxy Store",
        "com.amazon.venezia" => "Amazon Appstore",
        _ if p.system => "Came with your phone",
        _ => "",
    }
}

/// Apps for the Installed page. The Fluid apps are listed on their own. Everything someone can open or
/// added is an app, also when it came with the phone. The rest are parts of Android.
pub fn here(l: &[Installed], apps: &[Apk], saved: &Value) -> Vec<Package> {
    let l = l.iter().filter(|p| !is_fluid(&p.id));
    l.map(|p| {
        let a = twin(p, apps);
        let (source, id) = match (link(saved, &p.id), a) {
            (Some(r), _) => ("link".to_string(), r.to_string()),
            (_, Some(a)) => (fdroid::source(&a.repo), p.id.clone()),
            _ => ("android".to_string(), p.id.clone()),
        };
        Package {
            origin: if source == "android" { origin(p).into() } else { String::new() },
            source,
            id,
            name: p.name.clone(),
            summary: a.map(|a| a.summary.clone()).unwrap_or_default(),
            version: p.version.clone(),
            what: if p.system && !p.opens { "package" } else { "app" }.into(),
            icon: a
                .map(|a| a.icon.clone())
                .filter(|i| !i.is_empty())
                .unwrap_or_else(|| format!("phone:{}", p.id)),
            opens: p.opens,
            ..Default::default()
        }
    })
    .collect()
}

pub fn updates(l: &[Installed], apps: &[Apk], saved: &Value) -> Vec<Package> {
    let new = |p: &Package| {
        let i = l.iter().find(|i| i.id == p.id)?;
        let a = twin(i, apps).filter(|a| a.number > i.number)?;
        Some(Package { new_version: a.version.clone(), ..p.clone() })
    };
    here(l, apps, saved).iter().filter(|p| p.source != "link").filter_map(new).collect()
}

/// A page of the store on a phone, where Flathub's lists mean nothing.
pub fn browse(apps: &[Apk], list: &str, page: usize) -> Result<Vec<Value>, Error> {
    let groups: &[&str] = match list {
        "trending" | "popular" | "recently-added" | "recently-updated" => &[],
        "game" => &["Games"],
        "office" => &["Writing and planning", "Money and shopping"],
        "graphics" => &["Photos and drawing"],
        "audiovideo" => &["Music and video"],
        "security" => &["Security"],
        "network" => &["Internet", "Messages"],
        "utility" | "development" | "system" => &["Tools"],
        "education" | "science" => &["Reading and learning"],
        "healthfitness" => &["Health"],
        _ => return Err(Error::Failed("There is no such list.".into())),
    };
    let mut seen = std::collections::HashSet::new();
    let mut l: Vec<&Apk> = apps
        .iter()
        .filter(|a| groups.is_empty() || groups.contains(&fdroid::group(a)))
        .filter(|a| !a.icon.is_empty() && (list == "recently-updated" || !a.shots.is_empty()))
        .filter(|a| seen.insert(a.id.as_str()))
        .collect();
    match list {
        "recently-added" => l.sort_by_key(|a| std::cmp::Reverse(a.added)),
        // Nobody counts downloads there, on purpose. Many translations and pictures are a fair hint.
        "popular" => l.sort_by_key(|a| (std::cmp::Reverse(a.known), a.name.clone())),
        "trending" => l.sort_by_key(|a| {
            (std::cmp::Reverse(a.known.min(40) as i64 + (a.updated / 86_400_000)), a.name.clone())
        }),
        _ => l.sort_by_key(|a| std::cmp::Reverse(a.updated)),
    }
    let l: Vec<Package> = l.into_iter().skip((page.max(1) - 1) * 48).take(48).map(fdroid::package).collect();
    Ok(l.iter()
        .map(|p| {
            let a = apps.iter().find(|a| a.id == p.id);
            let mut v = serde_json::to_value(p).unwrap_or_default();
            v["foss"] = Value::Bool(true);
            v["license"] = a.map(|a| a.license.clone()).into();
            v["dev"] = a.map(|a| a.dev.clone()).into();
            v
        })
        .collect())
}

/// The same app for everyone on the same day.
pub fn pick<'a>(apps: &'a [Apk], day: &str) -> Option<&'a Apk> {
    let mut l: Vec<&Apk> =
        apps.iter().filter(|a| a.known > 12 && a.shots.len() > 1 && !a.icon.is_empty()).collect();
    l.sort_by(|a, b| a.id.cmp(&b.id));
    let n = day.bytes().fold(7usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize));
    (!l.is_empty()).then(|| l[n % l.len()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apk(id: &str, repo: &str, number: u64, signer: &str) -> Apk {
        Apk {
            id: id.into(),
            repo: repo.into(),
            name: id.into(),
            version: format!("1.{number}"),
            number,
            signer: signer.into(),
            ..Default::default()
        }
    }
    fn has(id: &str, number: u64, signer: &str) -> Installed {
        Installed {
            id: id.into(),
            name: id.into(),
            version: format!("1.{number}"),
            number,
            signer: signer.into(),
            opens: true,
            ..Default::default()
        }
    }

    #[test]
    fn only_the_same_maker_can_update_an_app() {
        let apps = [apk("a", "fdroid", 5, "aa"), apk("a", "izzy", 7, "bb"), apk("b", "fdroid", 2, "cc")];
        let l = [
            has("a", 4, "bb"),
            has("b", 1, "zz"),
            has("io.github.lin8x.fluidmusic", 1, "x"),
            Installed { system: true, opens: false, ..has("part", 1, "s") },
            Installed { system: true, ..has("camera", 1, "s") },
            has("c", 1, "q"),
        ];
        let saved = json!([{ "repo": "someone/lantern", "pkg": "c" }]);
        let play = Installed { from: "com.android.vending".into(), ..has("bank", 1, "s") };
        let h =
            here(&[play, l[0].clone(), Installed { system: true, ..has("camera", 1, "s") }], &apps, &saved);
        let from = |id: &str| h.iter().find(|p| p.id == id).map(|p| (p.source.as_str(), p.origin.as_str()));
        assert_eq!(from("bank"), Some(("android", "Google Play")));
        assert_eq!(from("camera"), Some(("android", "Came with your phone")));
        let h = here(&l, &apps, &saved);
        let s: Vec<(&str, &str)> = h.iter().map(|p| (p.source.as_str(), p.id.as_str())).collect();
        assert_eq!(
            s,
            [
                ("droid-izzy", "a"),
                ("android", "b"),
                ("android", "part"),
                ("android", "camera"),
                ("link", "someone/lantern")
            ]
        );
        let kinds: Vec<&str> = h.iter().map(|p| p.what.as_str()).collect();
        assert_eq!(
            kinds,
            ["app", "app", "package", "app", "app"],
            "an app that came with the phone is an app"
        );
        let u = updates(&l, &apps, &saved);
        assert_eq!((u.len(), u[0].new_version.as_str()), (1, "1.7"));
    }

    #[test]
    fn every_fluid_app_has_a_package_name() {
        for a in crate::fluid::APPS {
            assert!(fluid(a.id).is_some(), "{}", a.id);
        }
    }
}
