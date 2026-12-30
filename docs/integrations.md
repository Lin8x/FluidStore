# Sources

Every place FluidStore gets apps from, or will. The last column says what works today.

The list covers what KDE Discover and GNOME Software can use: distribution packages, Flatpak, Snap, firmware,
KDE Store, GNOME extensions, system images and web apps. Some of those are still planned.

## App stores

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| Fluid apps | Linux, Windows, Android, Server | Lin8x's own apps, straight from their signed releases. A new one shows up by itself once its project has a release: FluidStore looks at Lin8x's public projects. | Works. Real installs tried |
| Flathub | Linux | The main home for Flatpak apps. Sandboxed, and the same on every distribution. | Works. Real installs tried |
| Other Flatpak remotes | Linux | Flathub beta, Fedora, elementary AppCenter, GNOME Nightly, KDE Nightly, or any remote you add. | Works. Real installs tried |
| Snap Store | Linux | Canonical's store. Your system asks for the password. | Works for searching, listing and updates. Real installs not tried yet |
| AppImageHub | Linux | Single-file apps that run without installing. | Planned |
| Portable Linux Apps | Linux | The AM database: AppImages and portable builds, updated from their makers. | Planned |
| Soar packages | Linux | Static, portable binaries and AppImages from pkgforge. | Planned |
| WinGet | Windows | Microsoft's package manager and its community list. | Works. Real installs tried on Windows in CI |
| Microsoft Store | Windows | Free Store apps install here. Paid ones open in the Store. | Planned |
| Scoop | Windows | Portable apps and tools, no administrator needed. Add any bucket. | Built, but tested on made-up output only |
| Chocolatey | Windows | Community packages, or your own feed. | Works. Real installs tried on Windows in CI |
| F-Droid | Android, Linux | The free and open source Android catalog, built from source. | Works on Android, and on Linux through Waydroid |
| IzzyOnDroid | Android, Linux | More open source Android apps, straight from their makers. | Works on Android, and on Linux through Waydroid |
| Other F-Droid repositories | Android, Linux | More than a dozen known ones such as Guardian Project, microG, IronFox and Brave, and any address you add. | New on Linux. Reading all their lists works, real installs aren't tried yet |
| Google Play | Android, Linux | Play doesn't let other stores install from it. On Linux, FluidStore can swap in the Android that has Google Play, open it and search it, and shows what you installed there. | New on Linux, not tried yet |
| Accrescent | Android | Opens in Accrescent, a small privacy-focused store. | Planned, opens there only |

On an Android phone, everything that works on every phone is on from the start: the Fluid apps, web apps, GitHub and the
known F-Droid repositories. Four stay off, because they are for one kind of phone, replace parts of it or need a purchase:
microG, CalyxOS, NetHunter and Threema. What someone switched on or off always stays that way.

### Apps on GitHub

Search has a button that looks on GitHub too, for a few words or for everything one person made (`@name`,
`user:name` or `github.com/name`). GitHub can't search for the files in a release, so FluidStore looks at the newest
release of each project it finds and keeps the ones with a file for this device: an .apk, an AppImage, or an .exe or .msi.
Up to 40 projects are looked at for words, and the 60 last changed ones of a person. Copies of other projects, private
projects and trial releases are left out. GitHub is only asked when someone presses the button.

## System packages

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| APT | Linux | Debian, Ubuntu and Mint packages, plus PPAs and any other repository. | Works. Real installs tried |
| DNF | Linux | Fedora and RHEL packages, plus RPM Fusion and COPR. | Built, but tested on made-up output only |
| Zypper | Linux | openSUSE packages, plus the Open Build Service. | Built, but tested on made-up output only |
| Pacman | Linux | Arch, Manjaro and EndeavourOS packages. | Built, but tested on made-up output only |
| AUR | Linux | Community build recipes for Arch. The recipe is shown before it runs. | Planned |
| Alpine APK | Linux | Alpine and postmarketOS packages. | Built, but tested on made-up output only |
| XBPS | Linux | Void Linux packages. | Planned |
| Portage | Linux | Gentoo ebuilds, with USE flags you can edit. | Planned |
| eopkg | Linux | Solus packages. | Planned |
| Nix | Linux | nixpkgs and flakes, per user or for the whole system. | Planned |
| Guix | Linux | Guix packages and channels. | Planned |
| Image updates | Linux | rpm-ostree, bootc, systemd-sysupdate and SteamOS system images, with rollback. | Planned |
| Homebrew | Linux | Formulae and taps on Linux. | Built, but tested on made-up output only |
| Pacstall and deb-get | Linux | Community recipes for apps that ship their own .deb. | Planned |
| Distrobox | Linux | Apps from another distribution, in a container, in your launcher. | Planned |
| Windows' own list | Windows | Apps you installed by hand. FluidStore matches them to a source so they get updates. | Through WinGet |
| Windows Update | Windows | Windows and driver updates, beside everything else. | Planned |
| WSL distributions | Windows | Add a Linux distribution and manage its packages from here too. | Planned |

## Desktop add-ons

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| KDE Store | Linux | Themes, colors, wallpapers, icons, cursors, widgets, window frames, scripts and effects for Plasma. | New. Real installs and removals of nine kinds tried in a container, using them on a real Plasma desktop isn't tried yet |
| GNOME extensions | Linux | Shell extensions that fit your GNOME version. | Built, but not tried on a real GNOME yet |
| Cinnamon Spices | Linux | Applets, desklets, extensions and themes for Cinnamon. | Planned |
| Pling and Xfce, Budgie looks | Linux | Themes, icons and wallpapers for other desktops. | Planned |
| Open fonts | Linux, Windows | Google Fonts, Fontsource and Nerd Fonts, installed for every app. | Planned |

## Firmware and drivers

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| LVFS firmware | Linux | Firmware for your computer, dock, SSD, keyboard and more, through fwupd. | Lists devices and updates. Real updates not tried |
| Drivers | Linux, Windows | Graphics, Wi-Fi and printer drivers your computer can use. | Planned |

## Developer tools

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| Cargo | Linux, Windows | Rust command-line tools from crates.io. | Works for searching, listing. Real installs not tried yet. No update check |
| npm, pnpm and Bun | Linux, Windows | Global command-line tools from the npm registry. | Works for searching, listing and updates. Real installs not tried yet (npm only) |
| pipx and uv | Linux, Windows | Python apps from PyPI, each in its own environment. | Lists. Real installs not tried yet (pipx only, no search) |
| Go | Linux, Windows | Command-line tools installed with go install. | Planned |
| RubyGems | Linux, Windows | Ruby command-line tools. | Planned |
| Composer | Linux, Windows | Global PHP tools from Packagist. | Planned |
| .NET tools | Linux, Windows | Global tools from NuGet. | Planned |
| PowerShell Gallery | Windows | PowerShell modules and scripts. | Planned |
| Conda | Linux, Windows | conda-forge and other channels. | Planned |
| vcpkg | Linux, Windows | C and C++ libraries. | Planned |
| mise, asdf and SDKMAN | Linux, Windows | Versions of Node, Python, Java and other runtimes. | Planned |

## Releases and links

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| GitHub releases | Linux, Windows, Android | Paste any repository. FluidStore picks the right file for this device and keeps it updated. | AppImage on Linux, .exe and .msi on Windows. Tested with a stand-in project |
| GitLab releases | Linux, Windows, Android | The same for GitLab, gitlab.com or your own. | Planned |
| Codeberg and Forgejo | Linux, Windows, Android | The same for Codeberg, Forgejo and Gitea servers. | Planned |
| Direct links | Linux, Windows, Android | Any page or link with a download on it. FluidStore watches it for new versions. | Planned |

## Game libraries

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| Steam | Linux, Windows | Shows your installed Steam games in the launcher. Buying and updating stay in Steam. | Planned, opens there only |
| itch.io | Linux, Windows, Android | Your library from the itch app, plus links to free games. | Planned, opens there only |
| Heroic and Lutris | Linux, Windows | Games from GOG, Epic and others that you already have set up there. | Planned, opens there only |

## Web apps

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| Android apps on Linux | Linux | Free Android apps from F-Droid and IzzyOnDroid, in Android next to Linux (Waydroid). | New. Setting up, installing and opening worked with real Waydroid. Updating isn't confirmed, and removing may need a click inside Android |
| Web apps | Linux, Windows, Android | Turn any website into an app with its own window and icon. | Works on Linux and Windows with Chrome, Chromium, Edge, Brave or Vivaldi. On Android with the browser you use, tried in an emulator only |

## Containers and servers

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| Docker Hub | Linux, Server | Containers to run on this computer or your server. | Search, list and pull images. Running containers is planned |
| GHCR and Quay | Linux, Server | Images from GitHub, Red Hat Quay or your own registry. | Planned |
| Self-hosting catalogs | Linux, Server | Ready-made app templates for CasaOS, Portainer, Unraid and TrueNAS. | Planned |

## Your own

| Source | Platforms | What it covers | Status |
|---|---|---|---|
| Files on this device | Linux, Windows, Android | Open a .deb, .rpm, .flatpakref, .AppImage, .snap, .apk, .xapk, .msi, .exe or .zip and it installs from here. | Planned |
| Your own catalog | Linux, Windows, Android, Server | Point FluidStore at any JSON feed or web API and match its fields. | Catalog files and links work. Matching other feeds is planned |
| Plugins | Linux, Windows, Android, Server | Community sources that run in a sandbox and ask before they do anything. | Planned |

## Publishing your own apps

The other direction: the Publish page sends an app you make to stores. It starts from a release on GitHub, and GitHub does the work.

| Store | For | Needs | How it goes |
|---|---|---|---|
| Snap Store | Linux | An AppImage or .deb, an Ubuntu account, and a key made on Linux | Sent for you |
| AUR | Arch Linux | An AppImage or .deb, and an AUR account | Sent for you |
| WinGet | Windows | An .exe or .msi, and a GitHub key that may open requests | Sent for you, then Microsoft checks it |
| Chocolatey | Windows | An .exe or .msi, and a Chocolatey key | Sent for you, then their people check it |
| Your own Android store | Android | A signed .apk | An F-Droid style repository on your GitHub Pages. Nobody has to approve it |
| Google Play | Android | An .aab, a paid developer account, and the first upload by hand | Sent for you after that. Not tried with a real account yet |
| KDE Store | Plasma | A .plasmoid | You upload it, FluidStore shows how |
| IzzyOnDroid | Android | An open source app that wasn't made with AI | You ask them once, then they pick up new versions |
| F-Droid | Android | An open source app | You ask them once, then they build new versions |
| Flathub | Linux | A Flatpak you wrote yourself | By hand. Its rules don't allow packaging files made with AI |

## What can't be done

* **Google Play** doesn't let other stores install from it. FluidStore opens it, or its page for an app, and you
  press Install there. Some apps refuse to run on an Android that Google hasn't certified.
* **Exact versions** only work where the source still has the old one. Snap, Homebrew, Pacman, Alpine, Scoop,
  the Android catalogs and the desktop add-ons only offer the newest.
* **System packages** can't update by themselves, because your system asks for the password each time.
* **Paid Microsoft Store apps, Steam, GOG and Epic** keep buying and updating in their own apps.
  FluidStore shows and launches what you have.
* **Android** asks you to confirm installs unless Shizuku is set up.
* **macOS and iOS** aren't planned for now.
* **Android apps on Linux** need Waydroid and a kernel with binder. On X11 they open in one window;
  on Wayland each app can have its own. The catalogs are checked through HTTPS and their own hashes.
