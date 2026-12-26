#!/usr/bin/env python3
"""Write SHA256SUMS, SHA256SUMS-binaries and latest.json for the files in dist/.

    scripts/release-assets.py VERSION [--dist dist] [--notes notes.md]

SHA256SUMS            every release file (what install scripts and users verify)
SHA256SUMS-binaries   the executable inside each package, named {os}-{arch}[-appimage],
                      so a running app can check it is an official build (About > Verify)
latest.json           Tauri updater manifest with each bundle's minisign signature, read from
                      its .sig file (release.yml doesn't publish the .sig files)
"""
import argparse, datetime, hashlib, io, json, pathlib, subprocess, sys, tarfile, tempfile, zipfile

REPO = "Lin8x/FluidStore"


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("version")
    p.add_argument("--dist", default="dist")
    p.add_argument("--notes", default="")
    a = p.parse_args()
    v = a.version.lstrip("v")
    dist = pathlib.Path(a.dist)
    skip = {"SHA256SUMS", "SHA256SUMS.asc", "SHA256SUMS-binaries", "SHA256SUMS-binaries.asc", "latest.json"}
    files = sorted(f for f in dist.iterdir() if f.is_file() and f.name not in skip and not f.name.endswith(".sig"))
    (dist / "SHA256SUMS").write_text("".join(f"{sha(f.read_bytes())}  {f.name}\n" for f in files))

    bins = {}
    for arch in ("x86_64", "aarch64"):
        tgz = dist / f"FluidStore-linux-{arch}.tar.gz"
        if tgz.exists():
            with tarfile.open(tgz) as t:
                bins[f"linux-{arch}"] = sha(t.extractfile("FluidStore/fluidstore").read())
        img = dist / f"FluidStore-linux-{arch}.AppImage"
        if img.exists():
            bins[f"linux-{arch}-appimage"] = sha(img.read_bytes())
    win = dist / "FluidStore-windows-x64-portable.zip"
    if win.exists():
        with zipfile.ZipFile(win) as z:
            bins["windows-x86_64"] = sha(z.read("FluidStore.exe"))
    (dist / "SHA256SUMS-binaries").write_text("".join(f"{h}  {n}\n" for n, h in sorted(bins.items())))

    base = f"https://github.com/{REPO}/releases/download/v{v}"
    platforms = {}

    def add(key, asset):
        sig = dist / f"{asset}.sig"
        if (dist / asset).exists() and sig.exists():
            platforms[key] = {"signature": sig.read_text().strip(), "url": f"{base}/{asset}"}

    for arch in ("x86_64", "aarch64"):
        add(f"linux-{arch}", f"FluidStore-linux-{arch}.AppImage")
        add(f"linux-{arch}-appimage", f"FluidStore-linux-{arch}.AppImage")
        add(f"linux-{arch}-deb", f"FluidStore-linux-{'amd64' if arch == 'x86_64' else 'arm64'}.deb")
        add(f"linux-{arch}-rpm", f"FluidStore-linux-{arch}.rpm")
    add("windows-x86_64", "FluidStore-windows-x64-setup.exe")
    add("windows-x86_64-nsis", "FluidStore-windows-x64-setup.exe")
    add("windows-x86_64-msi", "FluidStore-windows-x64.msi")
    notes = pathlib.Path(a.notes).read_text() if a.notes else f"https://github.com/{REPO}/releases/tag/v{v}"
    latest = {"version": v, "notes": notes, "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "platforms": platforms}
    (dist / "latest.json").write_text(json.dumps(latest, indent=2) + "\n")
    # latest.json is itself a release file: list it too.
    with open(dist / "SHA256SUMS", "a") as f:
        f.write(f"{sha((dist / 'latest.json').read_bytes())}  latest.json\n")
    print(f"{len(files) + 1} files in SHA256SUMS, {len(bins)} binaries, {len(platforms)} updater platforms")


if __name__ == "__main__":
    main()
