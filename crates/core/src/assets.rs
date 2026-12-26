//! Picks the right file out of a release, for apps that come straight from GitHub, GitLab or Forgejo.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
    Android,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X64,
    Arm64,
    /// Older phones and many TV boxes.
    Arm32,
}

impl Os {
    pub fn here() -> Self {
        if cfg!(target_os = "android") {
            Os::Android
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}
impl Arch {
    pub fn here() -> Self {
        if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else if cfg!(target_arch = "arm") {
            Arch::Arm32
        } else {
            Arch::X64
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// What GitHub says the file's hash is. Empty for old uploads.
    #[serde(skip)]
    pub sha256: String,
}

/// The best file for this device, or nothing when the release has none. `system` is the package
/// format of the distribution ("deb", "rpm") and only breaks ties when `prefer_system` is set.
pub fn pick<'a>(files: &'a [Asset], os: Os, arch: Arch, system: Option<&str>) -> Option<&'a Asset> {
    files
        .iter()
        .filter_map(|f| score(&f.name, os, arch, system).map(|s| (s, f)))
        .max_by_key(|(s, f)| (*s, std::cmp::Reverse(f.name.len())))
        .map(|x| x.1)
}

fn score(name: &str, os: Os, arch: Arch, system: Option<&str>) -> Option<i32> {
    let n = name.to_lowercase();
    let words: Vec<&str> = n.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let has = |l: &[&str]| l.iter().any(|w| words.contains(w));
    // Signatures, checksums, source and parts that aren't the app.
    if has(&[
        "sig",
        "asc",
        "sha256",
        "sha256sums",
        "zsync",
        "sbom",
        "idsig",
        "src",
        "source",
        "debug",
        "symbols",
        "metainfo",
    ]) {
        return None;
    }
    let mut s = match os {
        Os::Linux if n.ends_with(".appimage") => 50,
        Os::Linux if n.ends_with(".deb") && system == Some("deb") => 60,
        Os::Linux if n.ends_with(".rpm") && system == Some("rpm") => 60,
        Os::Linux if n.ends_with(".flatpak") => 40,
        Os::Linux if (n.ends_with(".tar.gz") || n.ends_with(".tar.xz")) && n.contains("linux") => 20,
        Os::Windows if n.ends_with(".exe") => 50 + if n.contains("setup") { 5 } else { 0 },
        Os::Windows if n.ends_with(".msi") => 45,
        Os::Windows if n.ends_with(".zip") && n.contains("win") => 20,
        Os::Android if n.ends_with(".apk") => 50,
        _ => return None,
    };
    if words.contains(&"server") {
        return None;
    }
    // A command-line or agent build isn't the app, unless there is nothing else.
    if has(&["cli", "agent"]) {
        s -= 40;
    }
    let arm64 = has(&["arm64", "aarch64"]) || n.contains("arm64-v8a");
    let x64 = has(&["x64", "amd64"]) || n.contains("x86_64");
    let other = has(&["armeabi", "armv7", "armhf", "i386", "i686", "riscv64", "ppc64le", "s390x"])
        || (n.contains("x86") && !x64);
    let arm32 = has(&["armeabi", "armv7", "armhf"]) || n.contains("armeabi-v7a");
    if arch == Arch::Arm32 {
        return if arm32 { Some(s + 10) } else { (!arm64 && !x64 && !other).then_some(s) };
    }
    match (arch, arm64, x64) {
        (Arch::Arm64, true, _) | (Arch::X64, _, true) => s += 10,
        (_, false, false) if !other => {} // One file for every processor.
        _ => return None,
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best(files: &str, os: Os, arch: Arch, sys: Option<&str>) -> String {
        let l: Vec<Asset> = files
            .split_whitespace()
            .map(|n| Asset { name: n.into(), url: String::new(), size: 0, sha256: String::new() })
            .collect();
        pick(&l, os, arch, sys).map(|a| a.name.clone()).unwrap_or_default()
    }

    // File names from the Fluid apps' releases, which use several naming styles.
    const NET: &str = "FluidNettest-iOS.ipa FluidNettest-Linux-aarch64.AppImage FluidNettest-Linux-aarch64.AppImage.sig FluidNettest-Linux-x86_64.AppImage FluidNettest-Linux-x86_64.AppImage.sig FluidNettest-Linux-x86_64.deb FluidNettest-Linux-x86_64.rpm FluidNettest-Linux-x86_64.tar.gz FluidNettest-macOS.dmg FluidNettest-sbom.spdx.json FluidNettest-Server-Linux-amd64.deb FluidNettest-Server-Windows-x64.zip FluidNettest-web.zip FluidNettest-Windows-arm64-setup.exe FluidNettest-Windows-x64-portable.zip FluidNettest-Windows-x64-setup.exe FluidNettest-Windows-x64.msi FluidNettest.apk";
    const CAM: &str = "FluidCamera-arm64-v8a.apk FluidCamera-armeabi-v7a.apk FluidCamera-Linux-amd64.AppImage FluidCamera-Windows-x64.exe FluidCamera-x86_64.apk FluidCamera.apk latest.json SHA256SUMS SHA256SUMS.asc";
    const FILES: &str = "FluidFiles_0.4.0_amd64.deb FluidFiles_0.4.0_android.apk FluidFiles_0.4.0_linux-x64.tar.gz FluidFiles_0.4.0_windows-x64-setup.exe FluidFiles_0.4.0_x86_64.AppImage";

    #[test]
    fn picks_the_file_for_the_device() {
        use {Arch::*, Os::*};
        for (f, os, arch, sys, want) in [
            (NET, Linux, X64, None, "FluidNettest-Linux-x86_64.AppImage"),
            (NET, Linux, Arm64, None, "FluidNettest-Linux-aarch64.AppImage"),
            (NET, Linux, X64, Some("deb"), "FluidNettest-Linux-x86_64.deb"),
            (NET, Linux, X64, Some("rpm"), "FluidNettest-Linux-x86_64.rpm"),
            (NET, Windows, X64, None, "FluidNettest-Windows-x64-setup.exe"),
            (NET, Windows, Arm64, None, "FluidNettest-Windows-arm64-setup.exe"),
            (NET, Android, Arm64, None, "FluidNettest.apk"),
            (CAM, Android, Arm64, None, "FluidCamera-arm64-v8a.apk"),
            (CAM, Android, X64, None, "FluidCamera-x86_64.apk"),
            (CAM, Linux, Arm64, None, ""),
            (FILES, Linux, X64, None, "FluidFiles_0.4.0_x86_64.AppImage"),
            ("FluidTV-arm64-v8a.apk FluidTV-Server-Linux-amd64.tar.gz", Linux, X64, None, ""),
            (FILES, Android, Arm64, None, "FluidFiles_0.4.0_android.apk"),
        ] {
            assert_eq!(best(f, os, arch, sys), want, "{os:?} {arch:?} {sys:?}");
        }
    }
}
