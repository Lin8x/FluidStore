<div align="center">

<img src="docs/images/logo.png" width="112" height="112" alt="FluidStore logo">

# FluidStore

**Every app, one store.**

Find, install and update apps from every source your computer can use, in one place.<br>Flatpak, Snap, your system's packages, WinGet, F-Droid, GitHub and more.

<a href="https://github.com/Lin8x/FluidStore/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Lin8x/FluidStore?label=release&color=3bb85f&style=for-the-badge"></a> <a href="LICENSE"><img alt="Free and open source" src="https://img.shields.io/badge/free-open%20source-7b4fe0?style=for-the-badge"></a> <img alt="no account, no tracking" src="https://img.shields.io/badge/no%20account-no%20tracking-ff2d55?style=for-the-badge"><br><a href="https://github.com/Lin8x/FluidStore/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Lin8x/FluidStore/total?label=downloads&style=flat-square"></a> <a href="https://github.com/Lin8x/FluidStore/actions/workflows/ci.yml"><img alt="Tests" src="https://img.shields.io/github/actions/workflow/status/Lin8x/FluidStore/ci.yml?branch=main&label=tests&style=flat-square"></a> <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/github/license/Lin8x/FluidStore?style=flat-square"></a>

<br>

<a href="#linux"><img src="docs/images/get-linux.svg" height="56" alt="Get it for Linux"></a> <a href="#windows"><img src="docs/images/get-windows.svg" height="56" alt="Get it for Windows"></a> <a href="#android"><img src="docs/images/get-android.svg" height="56" alt="Get it for Android"></a><br><a href="https://github.com/Lin8x/FluidStore/releases"><img src="docs/images/get-releases.svg" height="56" alt="All releases and downloads"></a>

</div>

<br>

<p align="center">
  <img src="docs/images/card-1.webp" width="32%" alt="Every app, one store. Flatpak, Snap, WinGet, F-Droid, GitHub and more.">
  <img src="docs/images/card-2.webp" width="32%" alt="Choose where it comes from. One page per app, with every source it's in.">
  <img src="docs/images/card-3.webp" width="32%" alt="Update it all together. Whoever made it and wherever you got it.">
  <br><sub>FluidStore with made-up apps.</sub>
</p>

**Contents:** [Overview](#what-is-fluidstore) · [Features](#features) · [Coming later](#coming-later) · [Installation](#installation) ([Linux](#linux) · [Windows](#windows) · [Android](#android) · [Servers](#servers-and-the-command-line)) · [Updating](#updating-and-uninstalling) · [Verifying downloads](#verifying-downloads) · [Privacy](#privacy) · [Why I made this](#why-i-made-this) · [Building from source](#building-from-source) · [Documentation](#documentation) · [License](#license)

<br>

# What is FluidStore?

You want an app. You try the store that came with your computer and it isn't there, so you look on Flathub, and then on the maker's website, where three of the four download buttons are ads. You get it in the end. A few months later it's out of date, and you can't remember which of those places was supposed to update it.

FluidStore searches all of them at once. If an app is in three places you get one page for it, and you choose which one to install from. Then it keeps track, so everything updates together, whether it came from Flatpak, your system's packages or somebody's GitHub page.

You don't have to start over to use it, either. The apps you already have show up too, and if you remove FluidStore, they stay.

<br>

# Features


<p align="center">
  <img src="docs/images/how-it-works.svg" width="600" alt="Five app stores slide together into one search box. One app comes back, you press Get, and it says Installed.">
</p>

<table>
<tr>
<td width="50%" valign="top"><h3>🔎 Search every store at once</h3>Each app gets one page.</td>
<td width="50%" valign="top"><h3>⬆️ Update it all</h3>One button for everything.</td>
</tr>
<tr>
<td width="50%" valign="top"><h3>🔀 Pick where it comes from</h3>Change your mind later.</td>
<td width="50%" valign="top"><h3>🌐 Turn a website into an app</h3>YouTube, Gmail or any other.</td>
</tr>
<tr>
<td width="50%" valign="top"><h3>🤖 Get Android apps</h3>From F-Droid, GitHub and more.</td>
<td width="50%" valign="top"><h3>🗑️ Clean up</h3>Remove one app or many.</td>
</tr>
<tr>
<td width="50%" valign="top"><h3>📋 Move to a new computer</h3>Take your list of apps with you.</td>
<td width="50%" valign="top"><h3>🎨 Make it yours</h3>16 themes, light or dark.</td>
</tr>
</table>

<details>
<summary><b>See every feature</b></summary>
<br>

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





## Coming later

Servers, more sources (AUR, Microsoft Store, AppImageHub and others), plugins, linking devices, and going back to an older version. macOS and iOS aren't planned for now.

</details>

| An app's page | Updates |
|---|---|
| <img src="docs/images/screenshot-app.png" alt="An app's page with its license, version, size and the sources it comes from. Sample data."> | <img src="docs/images/screenshot-updates.png" alt="Updates grouped into Fluid apps, apps and games, and system. Sample data."> |

It works with 16 package tools today. [All sources and their status](docs/integrations.md).

<br>

# Installation

Free. No account. No ads. Pick your device to see how to install it.

<p align="center">
  <a href="#linux"><img src="docs/images/get-linux.svg" height="60" alt="Get it for Linux"></a> <a href="#windows"><img src="docs/images/get-windows.svg" height="60" alt="Get it for Windows"></a> <a href="#android"><img src="docs/images/get-android.svg" height="60" alt="Get it for Android"></a>
</p>

<p align="center">
  <a href="https://github.com/Lin8x/FluidStore/releases"><img src="docs/images/get-releases.svg" height="60" alt="All releases and downloads"></a>
</p>

## Linux

<p align="center">
  <a href="https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-amd64.deb"><img src="docs/images/get-deb.svg" height="60" alt="Download the .deb for Debian or Ubuntu"></a>
  <a href="https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.rpm"><img src="docs/images/get-rpm.svg" height="60" alt="Download the .rpm for Fedora or openSUSE"></a>
  <a href="https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.AppImage"><img src="docs/images/get-appimage.svg" height="60" alt="Download the AppImage for any Linux"></a>
  <a href="#linux-command"><img src="docs/images/get-command.svg" height="60" alt="Install with one command"></a>
</p>

<a id="linux-command"></a>**With one command:**

```sh
curl -fsSL https://raw.githubusercontent.com/Lin8x/FluidStore/main/install.sh | sh
```

Or download a file. Most PCs (Intel or AMD) need x86_64 or amd64. The ARM64 and aarch64 files are for ARM computers like a Raspberry Pi, and don't start on other PCs. These links always give the newest version:

* **AppImage:** [x86_64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.AppImage) · [ARM64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-aarch64.AppImage)
* **Debian and Ubuntu:** [amd64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-amd64.deb) · [arm64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-arm64.deb)
* **Fedora and openSUSE:** [x86_64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.rpm) · [aarch64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-aarch64.rpm)
* **Plain files:** [x86_64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-x86_64.tar.gz) · [aarch64](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-linux-aarch64.tar.gz)

FluidStore isn't offered as a Flatpak or Snap, because a sandbox would keep it from managing your other apps.

## Windows

For Windows 10 or 11.

<p align="center">
  <a href="https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64-setup.exe"><img src="docs/images/get-github.svg" height="60" alt="Download the .exe from GitHub"></a>
  <a href="https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64.msi"><img src="docs/images/get-msi.svg" height="60" alt="Download the .msi installer"></a>
  <a href="#windows-command"><img src="docs/images/get-command.svg" height="60" alt="Install with one command"></a>
</p>

* [**Installer**](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64-setup.exe) for your user, no administrator needed · [MSI](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64.msi) · [Portable .zip](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore-windows-x64-portable.zip)
* <a id="windows-command"></a>**With one command**, in PowerShell: `irm https://raw.githubusercontent.com/Lin8x/FluidStore/main/install.ps1 | iex`

Windows may warn that the publisher is unknown, because the app isn't code-signed yet. [Check the download](docs/verify.md), then choose **More info**, **Run anyway**.

## Android

<p align="center">
  <a href="https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore.apk"><img src="docs/images/get-github.svg" height="60" alt="Download the APK from GitHub"></a>
</p>

Android 8 or newer, on phones, tablets and TVs: [**FluidStore.apk**](https://github.com/Lin8x/FluidStore/releases/latest/download/FluidStore.apk)

Open the file and allow your browser to install apps when Android asks. FluidStore needs the same permission the first time you get an app from it. Apps come from F-Droid, IzzyOnDroid, more than a dozen other repositories, GitHub and the Fluid apps. Google Play doesn't let other stores install from it, so FluidStore opens it for you.

Android only updates an app with a copy from the same maker. If you have an app from Google Play, the copy from F-Droid usually can't update it.

## Servers and the command line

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

# Verifying downloads

Releases are signed with this OpenPGP key: `DC66 0D81 75B8 6457 4B3F 02AC 82E2 946E 6AC0 8EBF`. [How to check a download](docs/verify.md).

# Privacy

No account, no telemetry. FluidStore talks to flathub.org for the catalog (it sees what you search for), to github.com for Fluid apps, projects you add, searches you send there, apps you publish and its own updates, and your package managers talk to their own servers as always. When a change needs an administrator, your system asks. FluidStore never sees the password. Keys for publishing are locked on your device so that only your project on GitHub can use them.

# Why I made this

Remembering which app came from where, and which program is supposed to update it, is a computer's job. I wanted one place that did it and didn't care who ran the store.

In 2022 a man told Tim Cook that he couldn't send his mum certain videos, because he had an iPhone and she didn't, and asked if Apple would fix it. Cook's answer was ["Buy your mom an iPhone."](https://www.npr.org/2022/09/08/1121756012/iphone-android-text-message-green-blue-tim-cook) Apple had already talked about this in private. Years before, one of its executives [wrote in an email](https://www.theverge.com/2021/4/9/22375128/apple-imessage-android-eddy-cue-emails-epic-deposition) that putting iMessage on Android would make it easier for iPhone families to give their kids Android phones. The green bubble was a decision, and it sells iPhones.

Samsung does its own version of this. It ran ads making fun of Apple for taking away the headphone jack, and when it took away its own, it [quietly took the ads down](https://appleinsider.com/articles/19/08/08/samsung-removes-ads-mocking-apple-after-removing-headphone-jack).

After a while you see it everywhere. Your phone or your app won't do some ordinary thing, and you assume it must be hard. Usually it isn't. Somebody worked out that they'd make more money if you couldn't. That bothers me, because tech is the one place where a person with an idea can make almost anything, and most people only ever get to see the fences. You should have some of that freedom too.

So I want there to be free, open source versions of the apps we use every day. They should be safe, with all the code out in the open so anyone can check it. You should be able to back them up, and they should feel good enough that you'd put them on your mum's phone. I build them with AI because that's the quickest way for me to get an app to that point, keep it free, and still add the things people ask for. If something is missing or broken, [tell me](https://github.com/Lin8x/FluidStore/issues).

If you'd like to help me keep going, you can [support me on PayPal](https://paypal.me/parprogrammer) (@parprogrammer). The apps stay free either way.

<br>

# Building from source

```sh
pnpm --dir web install
scripts/build.sh          # Linux needs WebKitGTK 4.1. scripts/box.sh has everything in a container
```

There is a command-line version too: `cargo run -p fluidstore-cli -- help`.

# Documentation

[Sources](docs/integrations.md) · [Architecture](docs/architecture.md) · [Verifying downloads](docs/verify.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

# License

[Apache-2.0](LICENSE). Interface icons from [Phosphor](https://phosphoricons.com) (MIT).
