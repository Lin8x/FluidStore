use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Apps,
    System,
    Firmware,
    Dev,
    Servers,
}

/// What a source can do. The UI only offers what is listed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Can {
    Search,
    List,
    Updates,
    Install,
    Update,
    Remove,
    Hold,
    Info,
    Refresh,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Package {
    pub source: String,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// The installed version, or the offered one in search results.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// Set when an update is available.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub new_version: String,
    /// Remote, repository or channel inside the source.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub origin: String,
    /// What it is: app, game, addon, cli, container, package or firmware. Empty when nobody knows.
    #[serde(default, rename = "type", skip_serializing_if = "String::is_empty")]
    pub what: String,
    /// A web address, or a file on this device.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Can be opened from here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opens: bool,
    /// Kept on its version on purpose.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// In a catalog: get exactly this version and stay on it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exact: bool,
    /// The exact build, for sources that name builds by something other than the version.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub build: String,
    /// How much an update downloads, in the tool's own words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub size: String,
}

/// One command, never a shell line, so nothing in a package name can turn into a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub program: String,
    pub args: Vec<String>,
    /// Needs the system's own permission prompt first.
    pub admin: bool,
    /// Exit codes besides 0 that mean it worked, such as dnf's 100 for "there are updates".
    #[serde(skip)]
    pub ok: Vec<i32>,
}

impl Plan {
    pub fn new(program: &str, args: &[&str]) -> Self {
        Plan {
            program: program.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            admin: false,
            ok: vec![],
        }
    }
    pub fn admin(mut self) -> Self {
        self.admin = true;
        self
    }
    pub fn ok(mut self, codes: &[i32]) -> Self {
        self.ok = codes.to_vec();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Install {
        id: String,
        origin: String,
    },
    /// One version only, for sources that keep older ones.
    Exact {
        id: String,
        origin: String,
        version: String,
    },
    Update {
        id: String,
    },
    UpdateAll,
    Refresh,
    Remove {
        id: String,
        purge: bool,
    },
    Hold {
        id: String,
        on: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    Installed,
    Updates,
    Search(String),
    /// Everything the tool says about one package.
    Info(String),
    /// Packages kept on their version.
    Held,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Unsupported,
    BadId(String),
    Missing(String),
    Failed(String),
    Unreadable(String),
    Offline,
    Stopped,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unsupported => write!(f, "This source can't do that."),
            Error::BadId(id) => write!(f, "\"{id}\" isn't a valid package name."),
            Error::Missing(p) => write!(f, "{p} isn't on this device."),
            Error::Failed(m) => write!(f, "{m}"),
            Error::Offline => write!(f, "Couldn't connect. Check your internet connection."),
            Error::Stopped => write!(f, "Stopped. Nothing else was changed."),
            Error::Unreadable(m) => write!(f, "The answer couldn't be read: {m}"),
        }
    }
}
impl std::error::Error for Error {}

pub trait Source: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn kind(&self) -> Kind;
    /// The tool that must be on the device.
    fn program(&self) -> &'static str;
    fn can(&self) -> &'static [Can];
    fn query(&self, q: &Query) -> Result<Plan, Error>;
    fn parse(&self, q: &Query, out: &str) -> Result<Vec<Package>, Error>;
    fn act(&self, a: &Action) -> Result<Plan, Error>;
    /// Changes need the system's password prompt.
    fn admin(&self) -> bool;
    /// Can install one exact version.
    fn exact(&self) -> bool;
}

/// Package names go into arguments, so refuse anything that could be read as an option or a path.
pub fn check_id(id: &str) -> Result<&str, Error> {
    let ok = !id.is_empty()
        && id.len() <= 255
        && !id.contains("..")
        && id.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '@' || c == '_')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || "._-+@/:~".contains(c));
    ok.then_some(id).ok_or_else(|| Error::BadId(id.into()))
}

/// Search words also become an argument: no leading dash and no control characters.
pub fn clean_words(q: &str) -> String {
    let q: String = q.chars().filter(|c| !c.is_control()).take(200).collect();
    q.trim().trim_start_matches('-').trim().to_string()
}

/// Versions go into arguments too.
pub fn check_version(v: &str) -> Result<&str, Error> {
    let ok = !v.is_empty()
        && v.len() <= 128
        && v.starts_with(|c: char| c.is_ascii_alphanumeric())
        && v.chars().all(|c| c.is_ascii_alphanumeric() || "._-+~:".contains(c));
    ok.then_some(v).ok_or_else(|| Error::Failed(format!("\"{v}\" isn't a version FluidStore can ask for.")))
}
