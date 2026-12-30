<div align="center">

<img src="docs/images/logo.png" width="112" height="112" alt="FluidStore logo: a white shopping bag full of colorful apps">

# FluidStore

**Every app, one store.**

Find, install, update and manage apps from every source your computer can use.<br>Flatpak, Snap, your system's packages, WinGet, developer tools and GitHub releases, together in one place.

[![Latest release](https://img.shields.io/github/v/release/Lin8x/FluidStore?style=for-the-badge&label=release)](https://github.com/Lin8x/FluidStore/releases)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge)](LICENSE)
![No account, no tracking](https://img.shields.io/badge/no_account-no_tracking-2ea44f?style=for-the-badge)

[![CI](https://github.com/Lin8x/FluidStore/actions/workflows/ci.yml/badge.svg)](https://github.com/Lin8x/FluidStore/actions/workflows/ci.yml)

**[Linux](#linux) · [Windows](#windows) · [Android](#android) · [Servers](#servers-and-the-command-line) · [All releases and downloads](https://github.com/Lin8x/FluidStore/releases)**

<img src="docs/images/screenshot-today.png" width="860" alt="The Today page: an app of the day, your own apps and short lists of new ones. Sample data.">

<sub>Sample data. The apps shown are made up.</sub>

</div>

**Contents:** [Features](#features) · [Coming later](#coming-later) · [Installation](#installation) ([Linux](#linux) · [Windows](#windows) · [Android](#android)) · [Updating and uninstalling](#updating-and-uninstalling) · [Verifying downloads](#verifying-downloads) · [Privacy](#privacy) · [Building from source](#building-from-source) · [Documentation](#documentation) · [License](#license)

## Features

* **One page per app.** The same app from Flatpak, Snap and your system's packages is joined into one page. You choose where it comes from, and can switch later.
* **Search everything at once**, then narrow it down to apps, games, command-line tools, containers or system parts.
* **Update it all together:** apps, system packages, firmware and your Fluid apps.
* **Manage what you have:** hold a version, change what a Flatpak may reach, remove one app or many.
* **Opens your apps too,** including all the Fluid apps, and gets the ones you're missing from their signed releases.
* **Web apps:** YouTube, Instagram, Gmail and 70 more, or any website, in a window of their own. On Linux and Windows they need Chrome, Chromium, Edge, Brave or Vivaldi, and FluidStore gets you one if there is none. On Android they get an icon on your home screen and open in the browser you already use.
* **Android apps on Linux (new, lightly tested):** apps from F-Droid, IzzyOnDroid and more than a dozen other repositories through Waydroid, or Google Play inside it. FluidStore sets it up on Ubuntu and Debian. On X11 they open in one window. NVIDIA cards aren't supported by Waydroid.
* **Command line tools:** 90 well-known ones by category, with the command to type.
* **Made for your desktop:** themes, widgets, icons and wallpapers from the KDE Store on Plasma, and extensions on GNOME.
* **Updates your way:** by hand, or by themselves as often as you like, also when FluidStore is closed. Watch the live output if you want to.
* **Catalogs:** turn everything on your computer into one file for another one, kept current or at exact versions where the source still has them.
* **Your colors:** 16 themes, and every color can be changed.
* **Something went wrong?** Settings, About and updates, Log has a Copy button.
* **Add your own:** follow a GitHub project, add a Flatpak remote, or make a catalog of apps to share.
* **Publish your own apps (new):** a step-by-step guide sends an app you make to the Snap Store, AUR, WinGet, Chocolatey or an Android store of your own. Each package is tried first, and new releases can go out by themselves. [What each store needs](docs/integrations.md#publishing-your-own-apps).
* **Fits any window,** from phone-sized to ultrawide, with light, dark and true black, large text and full keyboard use.

| An app's page | Updates |
|---|---|
| <img src="docs/images/screenshot-app.png" alt="An app's page with its license, version, size and the sources it comes from. Sample data."> | <img src="docs/images/screenshot-updates.png" alt="Updates grouped into Fluid apps, apps and games, and system. Sample data."> |

It works with 16 package tools today. [All sources and their status](docs/integrations.md).

## Coming later

Servers, more sources (AUR, Microsoft Store, AppImageHub and others), plugins, linking devices, and going back to an older version. macOS and iOS aren't planned for now.

## Installation

### Linux

```sh
curl -fsSL https://raw.githubusercontent.com/Lin8x/FluidStore/main/install.sh | sh
```

Or download a file. Most PCs (Intel or AMD) need x86_64 or amd64. The ARM64 and aarch64 files are for ARM computers like a Raspberry Pi, and don't start on other PCs. These links always give the newest version:

* **AppImage:** [x86_64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.AppImage) · [ARM64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-aarch64.AppImage)
* **Debian and Ubuntu:** [amd64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-amd64.deb) · [arm64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-arm64.deb)
* **Fedora and openSUSE:** [x86_64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.rpm) · [aarch64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-aarch64.rpm)
* **Plain files:** [x86_64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.tar.gz) · [aarch64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-aarch64.tar.gz)

FluidStore isn't offered as a Flatpak or Snap, because a sandbox would keep it from managing your other apps.

### Windows

Windows 10 or 11.

* [**Installer**](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64-setup.exe) for your user, no administrator needed · [MSI](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64.msi) · [Portable .zip](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64-portable.zip)
* Or in PowerShell: `irm https://raw.githubusercontent.com/Lin8x/FluidStore/main/install.ps1 | iex`

Windows may warn that the publisher is unknown, because the app isn't code-signed yet. [Check the download](docs/verify.md), then choose **More info**, **Run anyway**.

### Android

Android 8 or newer, on phones, tablets and TVs: [**FluidStore.apk**](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore.apk)

Open the file and allow your browser to install apps when Android asks. FluidStore needs the same permission the first time you get an app from it. Apps come from F-Droid, IzzyOnDroid, more than a dozen other repositories, GitHub and the Fluid apps. Google Play doesn't let other stores install from it, so FluidStore opens it for you.

Android only updates an app with a copy from the same maker. If you have an app from Google Play, the copy from F-Droid usually can't update it.

### Servers and the command line

One small file without a desktop, for any Linux on x86_64 or ARM64:

```sh
curl -fsSL https://raw.githubusercontent.com/Lin8x/FluidStore/main/install-cli.sh | sh
```

As root it goes to `/usr/local/bin`, otherwise to `~/.local/bin`. On Windows, take [fluidstore-cli-windows-x64.exe](https://github.com/Lin8x/FluidStore/releases/latest/download/fluidstore-cli-windows-x64.exe). The Linux app understands the same commands.

```sh
fluidstore install nginx jq          # from your package manager, Flatpak, Snap, Docker Hub, npm, Cargo and more
fluidstore update                    # everything at once, with one password
sudo fluidstore auto on --every 12h  # by itself, system packages too (needs systemd)
fluidstore export server.json        # then "fluidstore import server.json" on the next server
fluidstore help
```

It shows the commands and asks before it changes anything. In scripts, add `--yes`, and `--json` to read the answers. `docker:name` gets an image; running containers isn't part of it yet.

## Updating and uninstalling

FluidStore updates itself: **Settings, About and updates**. It checks at most once a day and asks before it installs anything. Every update is checked against the release key first.

* **Linux script install:** `sh install.sh --uninstall` (add `--purge` to delete its settings too)
* **Packages:** `sudo apt remove fluid-store` or `sudo dnf remove fluid-store`
* **Windows:** Settings, Apps, Installed apps
* **Command line:** `fluidstore self-update`, and `sh install-cli.sh --uninstall`
* **Android:** press and hold the icon, then Uninstall

Your installed apps always stay.

## Verifying downloads

Releases are signed with this OpenPGP key: `DC66 0D81 75B8 6457 4B3F 02AC 82E2 946E 6AC0 8EBF`. [How to check a download](docs/verify.md).

## Privacy

No account, no telemetry. FluidStore talks to flathub.org for the catalog (it sees what you search for), to github.com for Fluid apps, projects you add, searches you send there, apps you publish and its own updates, and your package managers talk to their own servers as always. When a change needs an administrator, your system asks. FluidStore never sees the password. Keys for publishing are locked on your device so that only your project on GitHub can use them.

## Building from source

```sh
pnpm --dir web install
scripts/build.sh          # Linux needs WebKitGTK 4.1. scripts/box.sh has everything in a container
```

There is a command-line version too: `cargo run -p fluidstore-cli -- help`.

## Documentation

[Sources](docs/integrations.md) · [Architecture](docs/architecture.md) · [Verifying downloads](docs/verify.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## License

[Apache-2.0](LICENSE). Interface icons from [Phosphor](https://phosphoricons.com) (MIT).
