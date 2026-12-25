// Sample data. Every app, developer, review and device here is made up, except the names of the
// sources and the maintainer's Fluid apps (names, taglines and versions from their public releases).
(function () {
  const P = { linux: "Linux", windows: "Windows", android: "Android", server: "Server" };
  const C = { blue: ["#5db4ff", "#0a62e0"], green: ["#6be08f", "#149a48"], teal: ["#4fe3d0", "#078f8a"], orange: ["#ffbd5a", "#f0760f"], red: ["#ff8b7a", "#df3230"], purple: ["#b196ff", "#6a3fe0"], pink: ["#ff9cc4", "#dc3a7c"], indigo: ["#8d9bff", "#3d46d4"], ink: ["#5f6a80", "#1c2231"], gold: ["#ffe07a", "#e79a10"], sky: ["#a4e0ff", "#2f8fe0"], lime: ["#d3ee6a", "#6aa81a"], brown: ["#d9a877", "#8a4f22"], white: ["#ffffff", "#d5deeb"] };

  // ---- Sources. kind: apps | system | addons | firmware | dev | code | games | web | servers | custom
  // does: i install, u update, r remove, p permissions, v versions and rollback, x edit repositories, l launch only
  const src = (id, n, kind, plats, count, does, about, more = {}) => ({ id, n, kind, plats: plats.split(" "), count, does, about, ...more });
  const L = "linux", W = "windows", A = "android", D = "server";
  const SOURCES = [
    src("fluid", "Fluid apps", "apps", "linux windows android server", 14, "iurvl", "Lin8x's own apps, straight from their signed releases.", { pin: 1 }),
    src("flathub", "Flathub", "apps", L, 3410, "iurpvx", "The main home for Flatpak apps. Sandboxed, and the same on every distribution."),
    src("flatpak", "Other Flatpak remotes", "apps", L, 612, "iurpvx", "Flathub beta, Fedora, elementary AppCenter, GNOME Nightly, KDE Nightly, or any remote you add."),
    src("snap", "Snap Store", "apps", L, 6120, "iurpv", "Canonical's store. Pick a channel, hold updates or go back a revision."),
    src("appimagehub", "AppImageHub", "apps", L, 1480, "iurv", "Single-file apps that run without installing."),
    src("am", "Portable Linux Apps", "apps", L, 2700, "iurv", "The AM database: AppImages and portable builds, updated from their makers."),
    src("soar", "Soar packages", "apps", L, 1900, "iur", "Static, portable binaries and AppImages from pkgforge."),
    src("apt", "APT", "system", L, 68400, "iurvx", "Debian, Ubuntu and Mint packages, plus PPAs and any other repository."),
    src("dnf", "DNF", "system", L, 71200, "iurvx", "Fedora and RHEL packages, plus RPM Fusion and COPR."),
    src("zypper", "Zypper", "system", L, 48800, "iurvx", "openSUSE packages, plus the Open Build Service."),
    src("pacman", "Pacman", "system", L, 14900, "iurvx", "Arch, Manjaro and EndeavourOS packages."),
    src("aur", "AUR", "system", L, 98300, "iurv", "Community build recipes for Arch. The recipe is shown before it runs."),
    src("apk", "Alpine APK", "system", L, 26100, "iurx", "Alpine and postmarketOS packages."),
    src("xbps", "XBPS", "system", L, 14300, "iurx", "Void Linux packages."),
    src("portage", "Portage", "system", L, 19200, "iurx", "Gentoo ebuilds, with USE flags you can edit."),
    src("eopkg", "eopkg", "system", L, 9800, "iurx", "Solus packages."),
    src("nix", "Nix", "system", L, 122000, "iurvx", "nixpkgs and flakes, per user or for the whole system."),
    src("guix", "Guix", "system", L, 29500, "iurvx", "Guix packages and channels."),
    src("ostree", "Image updates", "system", L, 40, "uvx", "rpm-ostree, bootc, systemd-sysupdate and SteamOS system images, with rollback."),
    src("brew", "Homebrew", "system", L, 7900, "iurx", "Formulae and taps on Linux."),
    src("pacstall", "Pacstall and deb-get", "system", L, 1100, "iur", "Community recipes for apps that ship their own .deb."),
    src("distrobox", "Distrobox", "system", L, 60, "iurl", "Apps from another distribution, in a container, in your launcher."),
    src("fwupd", "LVFS firmware", "firmware", L, 5200, "uv", "Firmware for your computer, dock, SSD, keyboard and more, through fwupd."),
    src("drivers", "Drivers", "firmware", "linux windows", 120, "iurv", "Graphics, Wi-Fi and printer drivers your computer can use."),
    src("kde", "KDE Store", "addons", L, 32400, "iur", "Plasma widgets, themes, window rules, wallpapers, icons and cursors."),
    src("gnome", "GNOME extensions", "addons", L, 2300, "iurp", "Shell extensions, with their settings and on/off switch."),
    src("spices", "Cinnamon Spices", "addons", L, 900, "iur", "Applets, desklets, extensions and themes for Cinnamon."),
    src("pling", "Pling and Xfce, Budgie looks", "addons", L, 21000, "iur", "Themes, icons and wallpapers for other desktops."),
    src("fonts", "Open fonts", "addons", "linux windows", 1800, "iur", "Google Fonts, Fontsource and Nerd Fonts, installed for every app."),
    src("winget", "WinGet", "apps", W, 9800, "iurvx", "Microsoft's package manager and its community list."),
    src("msstore", "Microsoft Store", "apps", W, 58000, "iurl", "Free Store apps install here. Paid ones open in the Store."),
    src("scoop", "Scoop", "apps", W, 6400, "iurvx", "Portable apps and tools, no administrator needed. Add any bucket."),
    src("choco", "Chocolatey", "apps", W, 11200, "iurvx", "Community packages, or your own feed."),
    src("winapps", "Windows' own list", "system", W, 0, "rl", "Apps you installed by hand. FluidStore matches them to a source so they get updates."),
    src("winup", "Windows Update", "system", W, 12, "u", "Windows and driver updates, beside everything else."),
    src("wsl", "WSL distributions", "system", W, 18, "iurl", "Add a Linux distribution and manage its packages from here too."),
    src("fdroid", "F-Droid", "apps", A, 4600, "iurv", "The free and open source Android catalog, built from source."),
    src("izzy", "IzzyOnDroid", "apps", A, 1350, "iurv", "More open source Android apps, straight from their makers."),
    src("frepo", "Other F-Droid repositories", "apps", A, 420, "iurvx", "Guardian Project, microG, or any repository address or QR code."),
    src("play", "Google Play", "apps", A, 0, "l", "Opens the app's page in Google Play. Play doesn't let other stores install from it."),
    src("accrescent", "Accrescent", "apps", A, 60, "l", "Opens in Accrescent, a small privacy-focused store."),
    src("github", "GitHub releases", "code", "linux windows android", 0, "iurvx", "Paste any repository. FluidStore picks the right file for this device and keeps it updated."),
    src("gitlab", "GitLab releases", "code", "linux windows android", 0, "iurvx", "The same for GitLab, gitlab.com or your own."),
    src("codeberg", "Codeberg and Forgejo", "code", "linux windows android", 0, "iurvx", "The same for Codeberg, Forgejo and Gitea servers."),
    src("url", "Direct links", "code", "linux windows android", 0, "iurx", "Any page or link with a download on it. FluidStore watches it for new versions."),
    src("cargo", "Cargo", "dev", "linux windows", 21000, "iurv", "Rust command-line tools from crates.io."),
    src("npm", "npm, pnpm and Bun", "dev", "linux windows", 90000, "iurv", "Global command-line tools from the npm registry."),
    src("pipx", "pipx and uv", "dev", "linux windows", 48000, "iurv", "Python apps from PyPI, each in its own environment."),
    src("go", "Go", "dev", "linux windows", 9000, "iu", "Command-line tools installed with go install."),
    src("gem", "RubyGems", "dev", "linux windows", 12000, "iurv", "Ruby command-line tools."),
    src("composer", "Composer", "dev", "linux windows", 5200, "iurv", "Global PHP tools from Packagist."),
    src("dotnet", ".NET tools", "dev", "linux windows", 6900, "iurv", "Global tools from NuGet."),
    src("psgallery", "PowerShell Gallery", "dev", W, 13800, "iurv", "PowerShell modules and scripts."),
    src("conda", "Conda", "dev", "linux windows", 32000, "iurvx", "conda-forge and other channels."),
    src("vcpkg", "vcpkg", "dev", "linux windows", 2600, "iur", "C and C++ libraries."),
    src("mise", "mise, asdf and SDKMAN", "dev", "linux windows", 900, "iurv", "Versions of Node, Python, Java and other runtimes."),
    src("steam", "Steam", "games", "linux windows", 0, "l", "Shows your installed Steam games in the launcher. Buying and updating stay in Steam."),
    src("itch", "itch.io", "games", "linux windows android", 0, "l", "Your library from the itch app, plus links to free games."),
    src("heroic", "Heroic and Lutris", "games", "linux windows", 0, "l", "Games from GOG, Epic and others that you already have set up there."),
    src("pwa", "Web apps", "web", "linux windows android", 340, "iurx", "Turn any website into an app with its own window and icon."),
    src("docker", "Docker Hub", "servers", "linux server", 1000000, "iurvx", "Containers to run on this computer or your server."),
    src("ghcr", "GHCR and Quay", "servers", "linux server", 0, "iurvx", "Images from GitHub, Red Hat Quay or your own registry."),
    src("selfhost", "Self-hosting catalogs", "servers", "linux server", 1400, "iurx", "Ready-made app templates for CasaOS, Portainer, Unraid and TrueNAS."),
    src("file", "Files on this device", "custom", "linux windows android", 0, "iru", "Open a .deb, .rpm, .flatpakref, .AppImage, .snap, .apk, .xapk, .msi, .exe or .zip and it installs from here."),
    src("custom", "Your own catalog", "custom", "linux windows android server", 0, "iurx", "Point FluidStore at any JSON feed or web API and match its fields."),
    src("plugin", "Plugins", "custom", "linux windows android server", 0, "iurx", "Community sources that run in a sandbox and ask before they do anything."),
  ];
  const KINDS = { apps: ["App stores", "store", "blue"], system: ["System packages", "package", "ink"], addons: ["Desktop add-ons", "puzzle", "purple"], firmware: ["Firmware and drivers", "cpu", "orange"], dev: ["Developer tools", "terminal", "green"], code: ["Releases and links", "git-branch", "indigo"], games: ["Game libraries", "gamepad-2", "red"], web: ["Web apps", "globe", "sky"], servers: ["Containers and servers", "server", "teal"], custom: ["Your own", "plug", "pink"] };
  const ON = { linux: "fluid flathub snap appimagehub apt fwupd kde pwa github file cargo docker".split(" "), windows: "fluid winget msstore scoop winapps winup pwa github file".split(" "), android: "fluid fdroid izzy github pwa file".split(" "), server: "fluid docker ghcr selfhost".split(" ") };

  // ---- Fluid apps (real)
  const fl = (id, n, s, v, plats, cat, c, img) => ({ id, n, s, v, plats: plats.split(" "), cat, c, img: "apps/" + (img || n.replace(/ /g, "")) + ".svg", fluid: 1, type: "app", dev: "Lin8x", lic: "Apache-2.0", foss: 1, rate: 0, srcs: [["fluid", v, 0]] });
  const FLUID = [
    fl("fluidmusic", "FluidMusic", "Your music, on your terms", "0.27.0", "linux windows android server", "Music and video", C.pink),
    fl("fluidnettest", "FluidNettest", "Network and security toolkit", "0.7.1", "linux windows android server", "Developer tools", C.teal),
    fl("fluidbudgeting", "FluidBudgeting", "Take your money back", "0.11.0", "linux windows android server", "Work", C.blue),
    fl("fluidmessages", "FluidMessages", "Texts and chats in one inbox", "0.76.0", "linux windows android server", "Social", C.blue),
    fl("fluidlibrary", "FluidLibrary", "Your books, your shelf", "0.4.0", "linux windows android server", "Books", C.brown),
    fl("fluidgallery", "FluidGallery", "A private photo library", "0.9.0", "linux windows android server", "Photo and design", C.indigo),
    fl("fluidfiles", "FluidFiles", "Files, moved and backed up", "0.4.0", "linux windows android", "Utilities", C.ink),
    fl("fluidlink", "FluidLink", "Your phone and computers, as one", "0.1.3", "linux windows android", "Utilities", C.sky),
    fl("fluidcamera", "FluidCamera", "A private, fast camera", "0.7.0", "linux windows android", "Photo and design", C.ink),
    fl("fluidtv", "FluidTV Launcher", "A TV home screen without ads", "0.2.6", "android server", "Utilities", C.purple),
    fl("openpacketlab", "OpenPacketLab", "Build networks, watch packets", "0.1.9", "linux windows android server", "Education", C.sky),
    fl("opendirectory", "OpenDirectory", "Every computer you manage", "0.24.0", "linux windows android server", "Developer tools", C.blue),
    fl("fashionablyquick", "FashionablyQuick", "Outfits, sorted", "0.2.2", "linux windows android server", "Lifestyle", C.pink),
  ];
  FLUID.find((a) => a.id === "fluidmessages").img = "apps/FluidMessages.png";

  // ---- Made-up apps
  const ap = (n, g, c, cat, s, dev, rate, srcs, o = {}) => ({ id: n.toLowerCase().replace(/[^a-z0-9]+/g, "-"), n, g, c: C[c], cat, s, dev, rate, foss: 1, lic: "GPL-3.0", type: cat === "Games" ? "game" : "app", srcs: srcs.split(" ").map((x) => x.split(":")), plats: ["linux", "windows", "android"], ...o });
  const std = "flathub:4.2.1:148 snap:4.2.0:212 apt:3.9.4:41 appimagehub:4.2.1:139 aur:4.2.1:18 winget:4.2.1:122 scoop:4.2.1:118 choco:4.1.8:126 fdroid:4.2.1:28 izzy:4.2.1:27 github:4.2.1:0";
  const APPS = [
    ap("Pigment", "brush", "orange", "Photo and design", "Paint with brushes that feel real", "Atelier North", 4.8, std),
    ap("Halftone", "image", "purple", "Photo and design", "Fix, grade and retouch photos", "Halftone Project", 4.6, std),
    ap("Cutline", "film", "red", "Music and video", "Edit video on a clean timeline", "Reel Commons", 4.5, std),
    ap("Anchorpoint", "pencil", "teal", "Photo and design", "Draw logos and diagrams in vectors", "Anchorpoint", 4.7, std),
    ap("Beatgrid", "drum", "pink", "Music and video", "Make loops, beats and whole songs", "Oddmeter", 4.4, std),
    ap("Blockform", "box", "gold", "Photo and design", "Model, light and render in 3D", "Blockform Foundation", 4.9, std, { lic: "GPL-2.0" }),
    ap("Marginalia", "notebook-pen", "gold", "Work", "Notes that link to each other", "Quiet Tools", 4.8, std),
    ap("Ledgerline", "calculator", "green", "Work", "Spreadsheets for big tables", "Open Desk", 4.3, std),
    ap("Inkwell", "file-text", "blue", "Work", "Write documents, open any format", "Open Desk", 4.5, std),
    ap("Letterslot", "mail", "sky", "Social", "Calm email for every account", "Quiet Tools", 4.2, std),
    ap("Weekwise", "calendar", "red", "Work", "Plan the week at a glance", "Quiet Tools", 4.6, std),
    ap("Tasklane", "square-check", "indigo", "Work", "To-dos that sync with anything", "Lanehouse", 4.7, std),
    ap("Forgepad", "code", "ink", "Developer tools", "A fast editor for every language", "Forgepad", 4.8, std, { lic: "MIT" }),
    ap("Shellby", "terminal", "ink", "Developer tools", "A terminal with tabs and panes", "Shellby", 4.7, std),
    ap("Querybird", "database", "orange", "Developer tools", "Browse and query any database", "Perch Labs", 4.4, std),
    ap("Branchwise", "git-branch", "red", "Developer tools", "See your Git history clearly", "Perch Labs", 4.5, std),
    ap("Boxyard", "container", "blue", "Developer tools", "Run containers without the terminal", "Boxyard", 4.3, std),
    ap("Kestrel", "compass", "blue", "Social", "A private browser, no trackers", "Kestrel Browser", 4.6, std, { lic: "MPL-2.0" }),
    ap("Parley", "message-circle", "green", "Social", "Encrypted chats and calls", "Parley Foundation", 4.5, std),
    ap("Feedwell", "rss", "orange", "Books", "Every site you follow, in one place", "Quiet Tools", 4.7, std),
    ap("Reelhouse", "clapperboard", "ink", "Music and video", "Plays every video file there is", "Reel Commons", 4.9, std),
    ap("Dialtone", "radio", "brown", "Music and video", "Thousands of radio stations", "Oddmeter", 4.4, std),
    ap("Snapcrate", "archive", "teal", "Utilities", "Backups you can check and restore", "Crate Tools", 4.7, std),
    ap("Keyhole", "key-round", "gold", "Utilities", "Passwords in a file you own", "Keyhole", 4.8, std),
    ap("Gaugework", "gauge", "green", "Utilities", "See what your computer is doing", "Crate Tools", 4.6, std),
    ap("Clipstack", "copy", "purple", "Utilities", "Remembers everything you copy", "Crate Tools", 4.5, std),
    ap("Nightlamp", "moon", "indigo", "Utilities", "Warmer light after sunset", "Crate Tools", 4.4, std),
    ap("Starfinder", "telescope", "indigo", "Education", "The night sky from where you are", "Dome Society", 4.9, std),
    ap("Phrasebox", "languages", "pink", "Education", "Learn a language in short sessions", "Phrasebox", 4.3, std),
    ap("Protonic", "atom", "teal", "Education", "A periodic table you can play with", "Dome Society", 4.6, std),
    ap("Hexhollow", "swords", "red", "Games", "A role-playing game in a hex world", "Lantern Forge", 4.7, std),
    ap("Cartwheel Kart", "car", "sky", "Games", "Silly racing for four friends", "Wobble Works", 4.6, std),
    ap("Castle Quill", "castle", "brown", "Games", "Build a castle, write its story", "Lantern Forge", 4.4, std),
    ap("Dicewright", "dices", "purple", "Games", "Board games with real dice feel", "Tableside", 4.5, std),
    ap("Queen's Gate", "crown", "ink", "Games", "Chess, puzzles and lessons", "Tableside", 4.8, std),
    ap("Astrohaul", "rocket", "indigo", "Games", "Deliver cargo between planets", "Low Orbit", 4.7, std),
    ap("Ghostlight", "ghost", "teal", "Games", "A gentle haunted-theatre mystery", "Lantern Forge", 4.3, std),
    ap("Blockade", "blocks", "orange", "Games", "Slide blocks, free the van", "Wobble Works", 4.2, std),
    ap("Sprout Valley", "sprout", "green", "Games", "Farm, fish and meet the village", "Wobble Works", 4.9, std),
    ap("Trail Atlas", "map", "lime", "Lifestyle", "Offline maps for walking and cycling", "Contour", 4.7, std),
    ap("Larder", "utensils", "red", "Lifestyle", "Recipes and a shopping list", "Quiet Tools", 4.5, std),
    ap("Repcount", "dumbbell", "ink", "Lifestyle", "Track workouts with no account", "Contour", 4.4, std),
  ];
  const ADDONS = [
    ap("Battery Ring", "battery-charging", "green", "Desktop add-ons", "Plasma widget", "R. Okoye", 4.6, "kde:2.1:1", { type: "addon", plats: ["linux"] }),
    ap("Graphite Dawn", "palette", "ink", "Desktop add-ons", "Global theme for Plasma", "Studio Moth", 4.8, "kde:5.0:12", { type: "addon", plats: ["linux"] }),
    ap("Dock Nudge", "app-window", "blue", "Desktop add-ons", "GNOME extension", "L. Marsh", 4.4, "gnome:31:1", { type: "addon", plats: ["linux"] }),
    ap("Paperclip Icons", "layers", "gold", "Desktop add-ons", "Icon theme, 4,200 icons", "Studio Moth", 4.7, "kde:3.2:38 pling:3.2:38", { type: "addon", plats: ["linux"] }),
    ap("Harbour Mono", "type", "white", "Desktop add-ons", "A font for code", "Harbour Type", 4.9, "fonts:2.004:3", { type: "addon", plats: ["linux", "windows"], ink: "#1c2231" }),
    ap("Tidy Tiles", "layout-grid", "purple", "Desktop add-ons", "Window tiling for Plasma", "J. Ferro", 4.5, "kde:1.8:1", { type: "addon", plats: ["linux"] }),
  ];
  const TOOLS = [
    ap("ripfind", "search", "ink", "Developer tools", "Search files at full speed", "ripfind", 4.9, "cargo:14.1:5 apt:14.0:4 pacman:14.1:4 brew:14.1:4 scoop:14.1:4 winget:14.1:4", { type: "cli" }),
    ap("jsonpeek", "braces", "gold", "Developer tools", "Slice and filter JSON", "jsonpeek", 4.7, "apt:1.8:1 npm:1.8:2 brew:1.8:1 scoop:1.8:1", { type: "cli" }),
    ap("treewalk", "tree-pine", "green", "Developer tools", "Folders as a tree, with sizes", "treewalk", 4.5, "cargo:0.9:3 pipx:0.9:6 aur:0.9:3 winget:0.9:3", { type: "cli" }),
  ];
  const SERVER = [
    ap("Photoshelf", "camera", "pink", "Self-hosting", "Photo backup for the whole house", "Shelfware", 4.8, "docker:1.128:310 ghcr:1.128:310 selfhost:1.128:310", { type: "container", plats: ["server", "linux"] }),
    ap("Homeboard", "house", "sky", "Self-hosting", "A dashboard for your services", "Shelfware", 4.6, "docker:9.3:64 ghcr:9.3:64", { type: "container", plats: ["server", "linux"] }),
    ap("Hearth", "zap", "gold", "Self-hosting", "Smart home without the cloud", "Hearth", 4.9, "docker:2026.12:540 selfhost:2026.12:540", { type: "container", plats: ["server", "linux"] }),
    ap("Dropshelf", "cloud", "blue", "Self-hosting", "Your own file cloud", "Shelfware", 4.4, "docker:31.0:420 snap:31.0:390", { type: "container", plats: ["server", "linux"] }),
    ap("Watchtower Lite", "activity", "green", "Self-hosting", "Tells you when a service is down", "Perch Labs", 4.7, "docker:2.0:38", { type: "container", plats: ["server", "linux"] }),
    ap("Vaultkeep", "lock", "ink", "Self-hosting", "A password server for your family", "Keyhole", 4.8, "docker:1.32:42 ghcr:1.32:42", { type: "container", plats: ["server", "linux"] }),
  ];

  const more = (sub, l) => l.forEach(([n, g, c, s, dev, srcs]) => ADDONS.push(ap(n, g, c, "Desktop add-ons", s, dev, 4.5, srcs, { type: "addon", plats: sub === "Fonts" ? ["linux", "windows"] : ["linux"], sub })));
  Object.entries({ "battery-ring": "Widgets", "graphite-dawn": "Themes", "dock-nudge": "Extensions", "paperclip-icons": "Icons", "harbour-mono": "Fonts", "tidy-tiles": "Extensions" }).forEach(([id, sub]) => (ADDONS.find((a) => a.id === id).sub = sub));
  more("Widgets", [["Rain Check", "sun", "sky", "Weather on your desktop", "R. Okoye", "kde:1.4:1"], ["Next Train", "clock", "green", "Departures near you", "J. Ferro", "kde:0.9:1"]]);
  more("Themes", [["Paper Morning", "sun", "gold", "A light global theme", "Studio Moth", "kde:2.0:9"], ["Night Library", "moon", "indigo", "A dark theme for GTK apps", "L. Marsh", "pling:1.1:4"]]);
  more("Icons", [["Pencil Case", "pencil", "orange", "Hand-drawn icons, 2,900", "Studio Moth", "kde:1.0:30"]]);
  more("Fonts", [["Lantern Serif", "type", "brown", "For long reading", "Harbour Type", "fonts:1.3:2"], ["Pavement Sans", "type", "ink", "Friendly and wide", "Harbour Type", "fonts:3.0:2"]]);
  more("Extensions", [["Quiet Hours", "bell", "purple", "Mute by schedule, for GNOME", "L. Marsh", "gnome:12:1"]]);
  const WEB = [["Sketchpad Online", "brush", "pink", "Draw in the browser", "Photo and design"], ["Timetable", "calendar", "blue", "Your school week", "Education"], ["Map Table", "map", "lime", "Maps with your own pins", "Lifestyle"]].map(([n, g, c, s, cat]) => ap(n, g, c, cat, s, "Web app", 4.2, "pwa:1:0", { type: "web" }));
  const PKGS = [["libpigment", "Drawing library"], ["pigment-data", "Shared files for Pigment"], ["fonts-harbour", "Fonts for the whole system"], ["media-codecs", "Play more audio and video"], ["printer-support", "Drivers for most printers"], ["kernel-headers", "Needed to build drivers"]].map(([n, s]) => ap(n, "package", "ink", "System", s, "Your distribution", 0, "apt:1.4:3 dnf:1.4:3 pacman:1.4:3 winget:1.4:3", { type: "package", plats: ["linux"] }));
  // What a thing is. Every list and the search are organized by these.
  const TYPES = { app: ["Apps", "app-window", "blue"], game: ["Games", "gamepad-2", "purple"], addon: ["Add-ons", "puzzle", "orange"], cli: ["Command line", "terminal", "ink"], container: ["Self-hosted", "server", "teal"], web: ["Web apps", "globe", "sky"], package: ["System parts", "package", "brown"] };

  // Every source has its own icon.
  const LOOK = { fluid: "sparkles blue", flathub: "box ink", flatpak: "boxes indigo", snap: "feather orange", appimagehub: "disc-3 sky", am: "folder-open teal", soar: "plane blue", apt: "package red", dnf: "layers blue", zypper: "leaf green", pacman: "crosshair sky", aur: "users indigo", apk: "mountain blue", xbps: "atom green", portage: "hammer purple", eopkg: "compass ink", nix: "sparkles sky", guix: "crown gold", ostree: "copy teal", brew: "flask-conical gold", pacstall: "container pink", distrobox: "boxes brown", fwupd: "cpu orange", drivers: "usb ink", kde: "settings blue", gnome: "puzzle ink", spices: "utensils red", pling: "palette pink", fonts: "type brown", winget: "terminal blue", msstore: "store sky", scoop: "utensils pink", choco: "blocks brown", winapps: "app-window teal", winup: "refresh-cw blue", wsl: "terminal orange", fdroid: "bot blue", izzy: "bird orange", frepo: "database blue", play: "play green", accrescent: "moon purple", github: "git-branch ink", gitlab: "git-branch orange", codeberg: "mountain sky", url: "link indigo", cargo: "container brown", npm: "box red", pipx: "braces gold", go: "zap sky", gem: "spade red", composer: "music brown", dotnet: "code purple", psgallery: "terminal indigo", conda: "circle-arrow-down green", vcpkg: "blocks ink", mise: "layers pink", steam: "joystick ink", itch: "gamepad-2 red", heroic: "swords purple", pwa: "globe sky", docker: "container blue", ghcr: "server purple", selfhost: "house teal", file: "file-text sky", custom: "list pink", plugin: "plug purple" };
  SOURCES.forEach((s) => { const [g, c] = (LOOK[s.id] || "box ink").split(" "); s.g = g === "bot" ? "smartphone" : g; s.c = c; });

  const PLUGINS = [
    { id: "slack", n: "Slackware packages", g: "package", c: "ink", by: "M. Tanaka", kind: "Adds a source", s: "Search and install Slackware packages.", signed: 1, perms: [["globe", "Connects to packages.example.org"], ["terminal", "Runs slackpkg when you install something"]], on: 1 },
    { id: "editor", n: "Editor extensions", g: "code", c: "blue", by: "Perch Labs", kind: "Adds a source", s: "Extensions for Forgepad and similar editors.", signed: 1, perms: [["globe", "Connects to extensions.example.org"], ["folder", "Writes to your editor's extensions folder"]], on: 1 },
    { id: "router", n: "Router packages", g: "router", c: "teal", by: "Low Orbit", kind: "Adds a source", s: "Manage packages on an OpenWrt router.", signed: 1, perms: [["network", "Connects to one address you type in"]] },
    { id: "mods", n: "Game mods", g: "gamepad-2", c: "red", by: "Wobble Works", kind: "Adds a source", s: "Free mods for games you own.", signed: 1, perms: [["globe", "Connects to mods.example.org"], ["folder", "Writes to the game folders you pick"]] },
    { id: "brush", n: "Brush packs", g: "brush", c: "orange", by: "Atelier North", kind: "Adds a source", s: "Brushes and patterns for Pigment.", signed: 1, perms: [["globe", "Connects to brushes.example.org"]] },
    { id: "alt", n: "Swap suggestions", g: "arrow-up-down", c: "green", by: "Quiet Tools", kind: "Adds a feature", s: "Suggests an open source app when you look at a closed one.", signed: 1, perms: [["eye", "Sees which app page is open"]] },
    { id: "night", n: "Night updates", g: "moon", c: "indigo", by: "A. Reyes", kind: "Adds a feature", s: "Updates only between the hours you set.", signed: 0, perms: [["clock", "Starts updates on a schedule"]] },
  ];
  const CATALOGS = [{ id: "class", n: "Classroom apps", by: "You", mine: 1, apps: ["marginalia", "protonic", "starfinder", "phrasebox", "ledgerline"], url: "fluidstore.json" }, { id: "club", n: "Photo club picks", by: "Ines P.", apps: ["pigment", "halftone", "anchorpoint", "blockform"], url: "https://example.org/photo-club.json" }];

  // Lots: 1,200 more made-up apps, always the same ones.
  const A1 = "Amber Birch Cobalt Copper Cedar Dapper Ember Fable Flint Gable Hazel Indigo Juniper Kindle Lumen Maple Nimbus Opal Pepper Quartz Rowan Saffron Thistle Umber Velvet Willow Yarrow Zephyr Acorn Beacon".split(" ").filter((x) => x !== "Kindle");
  const B1 = "Notes:notebook-pen:Work Player:play:Music+and+video Studio:mic:Music+and+video Mail:mail:Social Code:code:Developer+tools Maps:map:Lifestyle Draw:pencil:Photo+and+design Chat:message-circle:Social Reader:book-open:Books Timer:timer:Utilities Vault:lock:Utilities Sync:refresh-cw:Utilities Quest:swords:Games Puzzle:puzzle:Games Racer:car:Games Tactics:crown:Games Lab:flask-conical:Education Atlas:globe:Education Budget:wallet:Work Board:square-check:Work Monitor:activity:Utilities Radio:radio:Music+and+video Pixel:image:Photo+and+design Script:terminal:Developer+tools Query:database:Developer+tools Garden:leaf:Lifestyle Recipes:utensils:Lifestyle Cards:dices:Games Archive:archive:Utilities Podcasts:podcast:Music+and+video Scan:scan-line:Utilities Kanban:layout-grid:Work Flight:plane:Games Fonts:type:Photo+and+design Tuner:guitar:Music+and+video Words:languages:Education Stars:star:Education Calc:calculator:Utilities Weather:sun:Lifestyle Trains:mountain:Games Keys:keyboard:Utilities Print:printer:Utilities".split(" ");
  const cols = Object.keys(C).filter((c) => c !== "white"), LOTS = [];
  const pick = ["flathub:2.4.0:88 github:2.4.0:0 winget:2.4.0:70 fdroid:2.4.0:14", "apt:1.9:22 snap:2.0:140 scoop:2.0:60 izzy:2.0:12", "appimagehub:3.1:96 flathub:3.1:84 choco:3.0:90 fdroid:3.1:19", "aur:0.8:9 apt:0.7:8 msstore:0.8:44 izzy:0.8:9"];
  A1.forEach((a, i) => B1.forEach((b, j) => { const [n, g, cat] = b.split(":"); LOTS.push(ap(`${a} ${n}`, g, cols[(i * 5 + j * 3) % cols.length], cat.replace(/\+/g, " "), { Games: "A small open source game", Work: "Gets things done quietly" }[cat] || "Free, open and light", `${a} Collective`, 3.4 + ((i * 7 + j * 13) % 16) / 10, pick[(i + j) % 4])); }));

  const CATS = [["Work", "briefcase", "blue"], ["Photo and design", "brush", "orange"], ["Music and video", "music", "pink"], ["Social", "message-circle", "green"], ["Games", "gamepad-2", "purple"], ["Developer tools", "code", "ink"], ["Utilities", "wrench", "teal"], ["Education", "graduation-cap", "indigo"], ["Books", "book-open", "brown"], ["Lifestyle", "leaf", "lime"], ["Desktop add-ons", "puzzle", "purple"], ["Self-hosting", "server", "sky"]];

  const pkg = (n, a, b, mb, s) => ({ n, from: a, to: b, mb, s });
  const SYS = { linux: [pkg("Linux kernel", "7.0.0-48", "7.0.0-51", 184, "apt"), pkg("Graphics stack (Mesa)", "26.2.1", "26.2.4", 61, "apt"), pkg("OpenSSL", "3.6.1", "3.6.2", 7, "apt"), pkg("Plasma desktop", "6.6.6", "6.6.7", 212, "apt"), pkg("GNOME runtime", "50.1", "50.2", 390, "flathub"), pkg("Freedesktop runtime", "26.08.4", "26.08.5", 240, "flathub")],
    windows: [pkg("Windows security update", "26200.7", "26200.9", 640, "winup"), pkg("Graphics driver", "32.0.1", "32.0.4", 812, "winup"), pkg("Visual C++ runtime", "14.44", "14.50", 24, "winget")],
    android: [], server: [pkg("Base image layers", "12.8", "12.9", 74, "docker")] };
  const FW = { linux: [pkg("Laptop system firmware", "1.18", "1.21", 22, "fwupd"), pkg("USB-C dock", "4.0.2", "4.1.0", 3, "fwupd")], windows: [pkg("SSD controller", "2B4Q", "3B2Q", 4, "winup")], android: [], server: [] };

  window.DATA = { TYPES, WEB, PKGS, PLUGINS, CATALOGS, P, C, SOURCES, KINDS, ON, FLUID, APPS, ADDONS, TOOLS, SERVER, LOTS, CATS, SYS, FW };
})();
