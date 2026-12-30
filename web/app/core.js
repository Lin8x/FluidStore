// FluidStore's window, part 1: talking to the engine, what is known, and small pieces of screen.
// The parts share the FS object: core, themes, views, pages, actions. No framework and no build step.
"use strict";
const FS = (() => {
  const T = window.__TAURI__, $ = (s, r = document) => r.querySelector(s), app = $("#app"), root = document.documentElement;
  const invoke = (c, a) => T.core.invoke(c, a), call = (cmd, args = {}) => invoke("call", { cmd, args });
  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const g = (n) => `<svg class="g" viewBox="0 0 256 256" aria-hidden="true">${GLYPHS[n] || GLYPHS.box}</svg>`;
  const num = (n) => Number(n || 0).toLocaleString();
  const size = (b) => !b ? "" : b >= 1e9 ? (b / 1e9).toFixed(1) + " GB" : b >= 1e6 ? Math.round(b / 1e6) + " MB" : Math.max(1, Math.round(b / 1e3)) + " kB";
  const ago = (t) => { const s = Date.now() / 1000 - t, r = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" }); return s < 3600 ? (s < 90 ? "Just now" : r.format(-Math.round(s / 60), "minute")) : s < 86400 ? r.format(-Math.round(s / 3600), "hour") : s < 86400 * 45 ? r.format(-Math.round(s / 86400), "day") : s < 86400 * 540 ? r.format(-Math.round(s / 2629800), "month") : r.format(-Math.round(s / 31557600), "year"); };
  const plain = (n) => String(n || "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

  const C = { blue: ["#2f95ff", "#0a78f0"], green: ["#3fd069", "#28b04e"], teal: ["#33c3c0", "#169c9c"], orange: ["#ffa62e", "#f58500"], red: ["#ff5d53", "#ea382e"], purple: ["#9a6bf5", "#7c48dd"], pink: ["#ff5b86", "#ea2f62"], indigo: ["#706ef0", "#524fd3"], ink: ["#7d8492", "#575e6b"], gold: ["#ffc93a", "#eda50b"], sky: ["#5cc6fb", "#249fe4"], brown: ["#b98d65", "#92683f"] };
  // What a thing is. Search and every list are organized by these.
  const TYPES = { app: ["Apps", "app-window", "blue"], game: ["Games", "gamepad-2", "purple"], addon: ["Add-ons", "puzzle", "orange"], cli: ["Command line", "terminal", "ink"], container: ["Containers", "server", "teal"], web: ["Web apps", "globe", "sky"], android: ["Android apps", "smartphone", "green"], package: ["System parts", "package", "brown"], firmware: ["Firmware", "cpu", "gold"] };
  const KINDS = { apps: "App stores", system: "System packages", firmware: "Firmware", dev: "Developer tools", servers: "Containers", releases: "Releases and links" };
  const LOOK = { fluid: "sparkles blue", link: "link indigo", web: "globe sky", fdroid: "smartphone green", flatpak: "box ink", snap: "feather orange", apt: "package red", dnf: "layers blue", zypper: "leaf green", pacman: "crosshair sky", apk: "mountain blue", brew: "flask-conical gold", fwupd: "cpu orange", kde: "palette sky", gnome: "puzzle indigo", android: "smartphone green", system: "layers blue", winget: "terminal blue", scoop: "utensils pink", choco: "blocks brown", cargo: "container brown", npm: "box red", pipx: "braces gold", docker: "container blue" };
  const ABOUT = { fluid: "Lin8x's own apps, straight from their signed releases.", link: "Apps you added from a GitHub project. FluidStore watches them for new versions.", fdroid: "The biggest catalog of free and open source Android apps.", kde: "Themes, widgets, icons and wallpapers for Plasma, from the KDE Store.", gnome: "Extensions for the GNOME desktop.", web: "Websites such as YouTube and Instagram, each in its own window with its own icon.", flatpak: "Flathub and any other remote. Apps run in a sandbox and are the same on every distribution.", snap: "Canonical's store. Apps update by themselves unless you hold them.", apt: "Debian, Ubuntu and Mint packages, plus PPAs you added.", dnf: "Fedora and RHEL packages, plus RPM Fusion and COPR if you added them.", zypper: "openSUSE packages.", pacman: "Arch packages. Updates always cover the whole system, because Arch needs that.", apk: "Alpine and postmarketOS packages.", brew: "Homebrew formulae and casks.", fwupd: "Firmware for your computer, dock, SSD and more.", winget: "Microsoft's package manager and its community list.", scoop: "Portable apps and tools, no administrator needed.", choco: "Community packages for Windows.", cargo: "Rust command-line tools from crates.io.", npm: "Command-line tools from the npm registry.", pipx: "Python apps, each in its own environment.", docker: "Images on this computer and Docker Hub." };
  const PLANNED = { linux: ["Fonts", "Cinnamon Spices", "AppImageHub", "Portable Linux Apps", "AUR", "Nix", "Portage", "XBPS", "Distrobox", "System images (rpm-ostree, bootc)", "Steam and itch.io launchers"], windows: ["Microsoft Store", "Windows Update", "Fonts", "PowerShell Gallery", "Steam and itch.io launchers"] };
  const CATS = [["office", "Work", "briefcase", "blue"], ["graphics", "Photo and design", "brush", "orange"], ["audiovideo", "Music and video", "music", "pink"], ["security", "Security", "shield-check", "red"], ["network", "Internet and social", "globe", "green"], ["development", "Developer tools", "code", "ink"], ["utility", "Utilities", "wrench", "teal"], ["education", "Education", "graduation-cap", "indigo"], ["science", "Science", "atom", "sky"], ["system", "System", "settings", "brown"], ["healthfitness", "Health", "heart", "pink"]];

  // ---- what is known right now ----
  const S = { about: { os: "linux" }, sources: [], inst: null, instMap: {}, byName: {}, upd: null, fluid: null, lists: {}, problems: [], jobs: {}, fail: {}, history: [], links: [], cats: [], stack: [{ v: "today" }], tab: "today", sheet: null, f: {}, sel: null, q: "", ty: "", sf: {}, res: null, page: {}, self: null, first: false, wiz: 0, online: true,
    byId: {}, outs: {}, checking: false, addons: null, tools: null, gh: null, set: {} };
  /** Everything Settings can change, as it is on a fresh install. */
  const FRESH = () => ({ theme: "system", day: "light", night: "dark", themes: [], accent: "", density: "Comfortable", ts: 1, hc: false, motion: "Full", every: 24, auto: "tell", bg: false, tell: true, keep: [], ask: true, foss: false, off: [], order: [], icon: "default", webway: "simple", webby: "", webask: true });
  Object.assign(S.set, FRESH(), { seen: false, checked: 0, news: "", known: null, no: [] });
  /** Settings from an older version, or from someone's file, in today's shape. */
  function settle(o) {
    const n = { ...o }; if ("daily" in n) { if (!n.daily && !("every" in n)) n.every = 0; delete n.daily; }
    n.accent = { blue: "", purple: "#6a3fe0", green: "#117a3d", orange: "#b34a00", pink: "#c02569" }[n.accent] ?? n.accent; if (n.motion === "Standard" && !("every" in n)) n.motion = "Full"; if (n.noflat) n.no = [...(n.no || []), "flatpak"]; delete n.noflat; return n;
  }
  const REG = {}; // every app seen, by key
  const keyOf = (p) => p.source + ":" + p.id;
  /** Makes one shape out of a search result, a catalog card or an installed package. */
  function card(x) {
    const from = x.from || [x], c = { key: keyOf(from[0]), name: x.name || from[0].name, summary: x.summary || "", type: x.type || from[0].type || "app", icon: x.icon || from.find((p) => p.icon)?.icon || "", flathub: x.flathub || "", dev: x.dev || x.extra?.dev || "", foss: x.foss ?? x.extra?.foss, license: x.license || x.extra?.license || "", verified: x.verified ?? x.extra?.verified, from };
    for (const k of ["cat", "cmd", "group", "kind", "downloads", "files", "score"]) if (x[k] != null) c[k] = x[k];
    const old = REG[c.key]; if (old) { for (const k of ["cat", "cmd", "group", "kind", "downloads", "files", "score"]) c[k] ??= old[k]; for (const p of old.from) if (!c.from.some((q) => keyOf(q) === keyOf(p))) c.from.push(p); c.flathub ||= old.flathub; c.icon ||= old.icon; c.dev ||= old.dev; c.summary ||= old.summary; c.foss ??= old.foss; if (c.type === "package") c.type = old.type; }
    return (REG[c.key] = c);
  }
  const src = (id) => S.sources.find((s) => s.id === id) || { id, name: { fluid: "Fluid apps", link: "GitHub", web: "Web apps", fdroid: "F-Droid", android: "Android", kde: "KDE Store", gnome: "GNOME extensions", system: "System updates" }[id] || S.droid?.repos?.find((x) => "droid-" + x.id === id)?.name || id, can: [], ready: id === "fluid" || id === "link" || (id === "web" && !!S.about.browser) || (droid(id) && !!S.droid?.ready) || (!!id && id === S.about.desktop) };
  /** FluidStore runs on Android itself, where the catalogs' apps are simply the apps. */
  const phone = () => S.about.os === "android";
  /** Android apps carry their catalog's id: "fdroid", "droid-izzy" and so on. "android" came from none of them. */
  const droid = (id) => id === "fdroid" || id === "android" || String(id).startsWith("droid-");
  const repoOn = (id) => id === "android" || (S.droid?.repos || []).some((x) => x.on && (x.id === id || "droid-" + x.id === id));
  /** Sources FluidStore looks after itself, without a package manager. */
  const ours = (id) => ["fluid", "link", "web", "kde", "gnome"].includes(id) || droid(id);
  const NEWS = () => S.sources.filter((s) => s.ready).map((s) => s.id).concat(S.about.desktop || [], S.about.browser ? "web" : []);
  /** Found on this computer since last time, and nobody decided about it yet. On a phone everything that works is simply on. */
  const found = () => S.set.known && !phone() ? NEWS().filter((id) => !S.set.known.includes(id) && !S.set.off.includes(id)) : [];
  const enabled = (id) => droid(id) ? !!S.droid?.ready && repoOn(id) : (src(id).ready || id === "fluid" || id === "link") && !S.set.off.includes(id) && !(S.set.known && !phone() && NEWS().includes(id) && !S.set.known.includes(id));
  const active = () => S.sources.filter((s) => enabled(s.id)).map((s) => s.id).concat(["web", S.about.desktop].filter((s) => s && enabled(s)), S.droid?.ready ? "fdroid" : []);
  const rank = (id) => { const i = S.set.order.indexOf(id); return i < 0 ? 100 + S.sources.findIndex((s) => s.id === id) : i; };
  /** The copy on this device, whichever source it came from. */
  const own = (c) => { for (const p of c.from) if (S.instMap[keyOf(p)]) return S.instMap[keyOf(p)]; if (phone()) { const x = c.from.find((p) => droid(p.source)); return x && S.byId[x.id]; } return ["app", "game"].includes(c.type) ? S.byName[plain(c.name)] : undefined; };
  const best = (c) => [...c.from].filter((p) => enabled(p.source)).sort((a, b) => rank(a.source) - rank(b.source))[0];
  const updOf = (p) => p && S.upd?.find((u) => keyOf(u) === keyOf(p));

  function setInstalled(list) { S.inst = list; S.instMap = Object.fromEntries(list.map((p) => [keyOf(p), p])); S.byName = {}; S.byId = Object.fromEntries(list.filter((p) => droid(p.source)).map((p) => [p.id, p])); for (const p of list) if (["app", "game"].includes(p.type)) S.byName[plain(p.name)] ||= p; }
  /** The icons the apps come with: most are pictures, some are drawings. One that came out later has none here yet. */
  const PNG = ["fluidbudgeting", "fluidgallery", "fluidmessages", "fluidmusic", "fluidnettest", "openpacketlab"], SVG = ["fashionablyquick", "fluidcamera", "fluidfiles", "fluidlauncher", "fluidlibrary", "fluidlink", "fluidtv", "opendirectory"];
  const fluidPkg = (x) => ({ ...x.app, icon: PNG.includes(x.app.id) ? `fluid/${x.app.id}.png` : SVG.includes(x.app.id) ? `fluid/${x.app.id}.svg` : "", can: x.can });

  // ---- loading ----
  let asked = 0;
  async function loadInstalled() {
    const n = ++asked, r = await call("installed", { only: active() }).catch((e) => ({ packages: [], problems: [{ name: "FluidStore", why: String(e) }] })); if (n !== asked) return;
    S.problems = r.problems; setInstalled(r.packages.concat((S.fluid || []).filter((x) => x.installed).map(fluidPkg)));
  }
  async function loadUpdates() { const r = await call("updates", { only: active() }).catch(() => null); if (r) { S.upd = r.packages.concat((S.fluid || []).filter((x) => x.update).map(fluidPkg)); S.updProblems = r.problems; } }
  async function loadFluid(check = true) {
    let l = await call("fluid", { check }).catch(() => null); if (!l) return;
    // The quick look only sees what is installed. What is known about the newest versions stays.
    if (!check) l = l.map((x) => { const o = S.fluid?.find((y) => y.app.id === x.app.id); if (!o?.known) return x; const version = x.installed ? x.app.version || o.app.version : ""; return { ...o, installed: x.installed, update: x.installed && o.update && version === o.app.version, app: { ...o.app, held: x.app.held, version } }; });
    if (!check || l.some((x) => !x.problem)) S.fluid = l; else { S.fluid ||= l; S.fluidWhy = l[0].problem; return; }
    S.fluidWhy = ""; if (S.inst) setInstalled(S.inst.filter((p) => p.source !== "fluid").concat(l.filter((x) => x.installed).map(fluidPkg)));
    if (S.upd) S.upd = S.upd.filter((p) => p.source !== "fluid").concat(l.filter((x) => x.update).map(fluidPkg));
    l.forEach((x) => card(fluidPkg(x)));
  }
  const keep = (c) => !(S.set.foss && c.foss === false);
  /** One change covers a package when it is about it, or about every update of its source. */
  const covers = (j, p) => (j.source === p.source && (j.id === p.id || !!j.ids?.includes(p.id))) || (j.all && (j.with || [j.source]).includes(p.source) && !!updOf(p));
  /** Whether Android can run here, and what its catalogs hold. One group in full, or a few of each. */
  async function loadDroid(group = "") { const d = await call("android", { group }).catch(() => null); if (!d) return; const gs = d.groups.map((x) => ({ ...x, apps: x.apps.map(card) })); if (group && S.droid) { const o = S.droid.groups.find((x) => x.group === group); if (o && gs[0]) Object.assign(o, gs[0], { full: 1 }); } else S.droid = { ...d, groups: gs }; }
  /** A catalog list, one page at a time. The last answer is shown at once while a new one loads. */
  async function list(name, page = 1) {
    const L = (S.lists[name] ||= { l: [], page: 0, end: false, busy: false, why: "" }); if (L.busy || L.page >= page || L.end) return L; L.busy = true;
    try { const l = (await call("browse", { list: name, page })).map(card); if (page === 1) L.l = []; const seen = new Set(L.l.map((c) => c.key)); L.l.push(...l.filter((c) => !seen.has(c.key))); L.page = page; L.end = l.length < (S.about.os === "windows" ? 1 : 40) || S.about.os === "windows"; L.why = ""; S.online = true; }
    catch (e) { L.why = String(e); S.online = false; }
    L.busy = false; return L;
  }

  // ---- saving ----
  let st; const save = () => { clearTimeout(st); st = setTimeout(() => call("save", { key: "settings", value: S.set }).catch(() => {}), 250); };
  const saveCats = () => call("save", { key: "catalogs", value: S.cats }).catch(() => {});

  // ---- icons ----
  const HOSTS = /^https:\/\/(dl\.flathub\.org|f-droid\.org|apt\.izzysoft\.de|extensions\.gnome\.org|avatars\.githubusercontent\.com)\//;
  const local = {}; // path to data address
  function icon(c, s) {
    const z = s ? ` style="--s:${s}px"` : "", i = c.icon || "";
    if (/^https:\/\/images\.pling\.com\//.test(i)) return `<span class="ic pic"${z}><img src="${esc(i)}" alt="" loading="lazy" data-fall="${esc(c.key || "")}"></span>`;
    if (i.startsWith("fluid/") || i.startsWith("sites/")) return `<span class="ic img${i.startsWith("fluid/") ? " own" : ""}"${z}><img src="${esc(i)}" alt=""></span>`;
    if ((i.startsWith("/") || i.startsWith("phone:") || i.startsWith("https://") && (HOSTS.test(i) || (S.droid?.repos || []).some((x) => i.startsWith(x.url)))) && local[i] !== "") return `<span class="ic shp"${z}><img ${local[i] ? `src="${local[i]}"` : `data-p="${esc(i)}"`} alt="" data-fall="${esc(c.key || "")}"></span>`;
    if (i.startsWith("web:")) return `<span class="ic letter"${s ? ` style="--s:${s}px;` : ' style="'}--c1:color-mix(in srgb,#${i.slice(4)} 82%,#fff);--c2:#${i.slice(4)}"><b>${esc([...c.name][0].toUpperCase())}</b></span>`;
    const h = [...(c.name || "x")].reduce((n, x) => (n * 31 + x.charCodeAt(0)) >>> 0, 7), k = Object.values(C)[h % 11], t = TYPES[c.type] || TYPES.app, [a, b, f] = c.type === "cli" ? ["#333c50", "#12161f", k[0]] : c.type === "package" ? ["#ffffff", "#dde3ec", "#8a5a2c"] : [k[0], k[1], "#fff"];
    return `<span class="ic none" style="--c1:${a};--c2:${b};--gi:${f};${s ? `--s:${s}px` : ""}"><svg viewBox="0 0 256 256">${GLYPHS[t[1]]}</svg></span>`;
  }
  /** Fetches an icon and gives it the shape all of them have. A few at a time, each one once. */
  const line = [], going = {}; let busy = 0;
  const shaped = (p) => going[p] ??= new Promise((ok) => { line.push([p, ok]); step(); }).then((v) => { local[p] = v; delete going[p]; return v; });
  async function step() {
    if (busy >= 6 || !line.length) return; const [p, ok] = line.shift(); busy++;
    try { ok(await SHAPE.icon(await (p.startsWith("https://") ? call("picture", { url: p }) : invoke("app_icon", { path: p })))); } catch { ok(""); }
    busy--; step();
  }
  const see = new IntersectionObserver((e) => e.forEach(async (x) => { if (!x.isIntersecting) return; see.unobserve(x.target); const p = x.target.dataset.p; if (!p) return; const v = local[p] ?? await shaped(p); if (v) x.target.src = v; else fall(x.target); }), { rootMargin: "300px" });
  function fall(img) { const w = img.closest(".ic"), c = REG[img.dataset.fall] || { name: img.dataset.fall || "x", type: "app" }; if (!w) return; const d = document.createElement("div"); d.innerHTML = icon({ ...c, icon: "" }); d.firstChild.style.setProperty("--s", w.style.getPropertyValue("--s") || ""); w.replaceWith(d.firstChild); }
  document.addEventListener("error", (e) => { if (e.target.tagName === "IMG" && "fall" in e.target.dataset) fall(e.target); else if (e.target.closest?.(".shots")) e.target.closest("figure").remove(); }, true);
  /** A plain symbol in the accent color, as in Apple's App Store. Only good, careful and bad have their own. */
  const MEANS = { "check green": "good", "circle-check green": "good", "triangle-alert orange": "warn", "x red": "bad", "trash-2 red": "bad", "triangle-alert red": "bad" };
  const tile = (gl, c, s = 32) => `<span class="ic tl ${MEANS[`${gl} ${c}`] || ""}" style="--s:${s}px"><svg viewBox="0 0 256 256">${GLYPHS[gl]}</svg></span>`;
  const stile = (id, z = 32) => tile(...(LOOK[id] || "box ink").split(" "), z);

  return { phone, T, $, app, root, invoke, call, esc, g, num, size, ago, plain, C, TYPES, KINDS, LOOK, ABOUT, PLANNED, CATS, S, REG, keyOf, card, src, enabled, active, rank, own, best, updOf, setInstalled, fluidPkg, FRESH, settle, droid, ours, found, NEWS, covers, repoOn, loadInstalled, loadUpdates, loadFluid, loadDroid, list, keep, save, saveCats, icon, see, tile, stile };
})();
