// FluidStore's window, part 1: talking to the engine, what is known, and small pieces of screen.
// The three parts share the FS object. No framework and no build step.
"use strict";
const FS = (() => {
  const T = window.__TAURI__, $ = (s, r = document) => r.querySelector(s), app = $("#app"), root = document.documentElement;
  const invoke = (c, a) => T.core.invoke(c, a), call = (cmd, args = {}) => invoke("call", { cmd, args });
  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const g = (n) => `<svg class="g" viewBox="0 0 24 24" aria-hidden="true">${GLYPHS[n] || GLYPHS.box}</svg>`;
  const num = (n) => Number(n || 0).toLocaleString();
  const size = (b) => !b ? "" : b >= 1e9 ? (b / 1e9).toFixed(1) + " GB" : b >= 1e6 ? Math.round(b / 1e6) + " MB" : Math.max(1, Math.round(b / 1e3)) + " kB";
  const ago = (t) => { const s = Date.now() / 1000 - t, r = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" }); return s < 3600 ? (s < 90 ? "Just now" : r.format(-Math.round(s / 60), "minute")) : s < 86400 ? r.format(-Math.round(s / 3600), "hour") : s < 86400 * 45 ? r.format(-Math.round(s / 86400), "day") : s < 86400 * 540 ? r.format(-Math.round(s / 2629800), "month") : r.format(-Math.round(s / 31557600), "year"); };
  const plain = (n) => String(n || "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

  const C = { blue: ["#5db4ff", "#0a62e0"], green: ["#6be08f", "#149a48"], teal: ["#4fe3d0", "#078f8a"], orange: ["#ffbd5a", "#f0760f"], red: ["#ff8b7a", "#df3230"], purple: ["#b196ff", "#6a3fe0"], pink: ["#ff9cc4", "#dc3a7c"], indigo: ["#8d9bff", "#3d46d4"], ink: ["#5f6a80", "#1c2231"], gold: ["#ffe07a", "#e79a10"], sky: ["#a4e0ff", "#2f8fe0"], brown: ["#d9a877", "#8a4f22"] };
  // What a thing is. Search and every list are organized by these.
  const TYPES = { app: ["Apps", "app-window", "blue"], game: ["Games", "gamepad-2", "purple"], addon: ["Add-ons", "puzzle", "orange"], cli: ["Command line", "terminal", "ink"], container: ["Containers", "server", "teal"], web: ["Web apps", "globe", "sky"], android: ["Android apps", "smartphone", "green"], package: ["System parts", "package", "brown"], firmware: ["Firmware", "cpu", "gold"] };
  const KINDS = { apps: "App stores", system: "System packages", firmware: "Firmware", dev: "Developer tools", servers: "Containers", releases: "Releases and links" };
  const LOOK = { fluid: "sparkles blue", link: "link indigo", web: "globe sky", fdroid: "smartphone green", flatpak: "box ink", snap: "feather orange", apt: "package red", dnf: "layers blue", zypper: "leaf green", pacman: "crosshair sky", apk: "mountain blue", brew: "flask-conical gold", fwupd: "cpu orange", winget: "terminal blue", scoop: "utensils pink", choco: "blocks brown", cargo: "container brown", npm: "box red", pipx: "braces gold", docker: "container blue" };
  const ABOUT = { fluid: "Lin8x's own apps, straight from their signed releases.", link: "Apps you added from a GitHub project. FluidStore watches them for new versions.", fdroid: "Free Android apps from F-Droid and IzzyOnDroid. They run in Android, next to Linux.", web: "Websites such as YouTube and Instagram, each in its own window with its own icon.", flatpak: "Flathub and any other remote. Apps run in a sandbox and are the same on every distribution.", snap: "Canonical's store. Apps update by themselves unless you hold them.", apt: "Debian, Ubuntu and Mint packages, plus PPAs you added.", dnf: "Fedora and RHEL packages, plus RPM Fusion and COPR if you added them.", zypper: "openSUSE packages.", pacman: "Arch packages. Updates always cover the whole system, because Arch needs that.", apk: "Alpine and postmarketOS packages.", brew: "Homebrew formulae and casks.", fwupd: "Firmware for your computer, dock, SSD and more.", winget: "Microsoft's package manager and its community list.", scoop: "Portable apps and tools, no administrator needed.", choco: "Community packages for Windows.", cargo: "Rust command-line tools from crates.io.", npm: "Command-line tools from the npm registry.", pipx: "Python apps, each in its own environment.", docker: "Images on this computer and Docker Hub." };
  const PLANNED = { linux: ["KDE Store", "GNOME extensions", "Fonts", "AppImageHub", "Portable Linux Apps", "AUR", "Nix", "Portage", "XBPS", "Distrobox", "System images (rpm-ostree, bootc)", "Steam and itch.io launchers"], windows: ["Microsoft Store", "Windows Update", "Fonts", "PowerShell Gallery", "Steam and itch.io launchers"] };
  const CATS = [["office", "Work", "briefcase", "blue"], ["graphics", "Photo and design", "brush", "orange"], ["audiovideo", "Music and video", "music", "pink"], ["security", "Security", "shield-check", "red"], ["network", "Internet and social", "globe", "green"], ["development", "Developer tools", "code", "ink"], ["utility", "Utilities", "wrench", "teal"], ["education", "Education", "graduation-cap", "indigo"], ["science", "Science", "atom", "sky"], ["system", "System", "settings", "brown"], ["healthfitness", "Health", "heart", "pink"]];

  // ---- what is known right now ----
  const S = { about: { os: "linux" }, sources: [], inst: null, instMap: {}, byName: {}, upd: null, fluid: null, lists: {}, problems: [], jobs: {}, fail: {}, history: [], links: [], cats: [], stack: [{ v: "today" }], tab: "today", sheet: null, f: {}, sel: null, q: "", ty: "", sf: {}, res: null, page: {}, self: null, first: false, wiz: 0, online: true,
    set: { theme: "system", accent: "blue", density: "Comfortable", ts: 1, hc: false, motion: "Standard", daily: true, ask: true, foss: false, off: [], order: [], icon: "default", seen: false, checked: 0, news: "" } };
  const REG = {}; // every app seen, by key
  const keyOf = (p) => p.source + ":" + p.id;
  /** Makes one shape out of a search result, a catalog card or an installed package. */
  function card(x) {
    const from = x.from || [x], c = { key: keyOf(from[0]), name: x.name || from[0].name, summary: x.summary || "", type: x.type || from[0].type || "app", icon: x.icon || from.find((p) => p.icon)?.icon || "", flathub: x.flathub || "", dev: x.dev || x.extra?.dev || "", foss: x.foss ?? x.extra?.foss, license: x.license || x.extra?.license || "", verified: x.verified ?? x.extra?.verified, from };
    const old = REG[c.key]; if (old) { for (const p of old.from) if (!c.from.some((q) => keyOf(q) === keyOf(p))) c.from.push(p); c.flathub ||= old.flathub; c.icon ||= old.icon; c.dev ||= old.dev; c.summary ||= old.summary; c.foss ??= old.foss; if (c.type === "package") c.type = old.type; }
    return (REG[c.key] = c);
  }
  const src = (id) => S.sources.find((s) => s.id === id) || { id, name: { fluid: "Fluid apps", link: "GitHub", web: "Web apps", fdroid: "F-Droid" }[id] || id, can: [], ready: id === "fluid" || id === "link" || (id === "web" && !!S.about.browser) || (id === "fdroid" && !!S.droid?.ready) };
  const enabled = (id) => (src(id).ready || id === "fluid" || id === "link") && !S.set.off.includes(id);
  const active = () => S.sources.filter((s) => enabled(s.id)).map((s) => s.id).concat(["web", "fdroid"].filter((s) => !S.set.off.includes(s)));
  const rank = (id) => { const i = S.set.order.indexOf(id); return i < 0 ? 100 + S.sources.findIndex((s) => s.id === id) : i; };
  /** The copy on this device, whichever source it came from. */
  const own = (c) => { for (const p of c.from) if (S.instMap[keyOf(p)]) return S.instMap[keyOf(p)]; return ["app", "game"].includes(c.type) ? S.byName[plain(c.name)] : undefined; };
  const best = (c) => [...c.from].filter((p) => enabled(p.source)).sort((a, b) => rank(a.source) - rank(b.source))[0];
  const updOf = (p) => p && S.upd?.find((u) => keyOf(u) === keyOf(p));

  function setInstalled(list) { S.inst = list; S.instMap = Object.fromEntries(list.map((p) => [keyOf(p), p])); S.byName = {}; for (const p of list) if (["app", "game"].includes(p.type)) S.byName[plain(p.name)] ||= p; }
  const fluidPkg = (x) => ({ ...x.app, icon: "fluid/" + x.app.id + (x.app.id === "fluidmessages" ? ".png" : ".svg"), can: x.can });

  // ---- loading ----
  let asked = 0;
  async function loadInstalled() {
    const n = ++asked, r = await call("installed", { only: active() }).catch((e) => ({ packages: [], problems: [{ name: "FluidStore", why: String(e) }] })); if (n !== asked) return;
    S.problems = r.problems; setInstalled(r.packages.concat((S.fluid || []).filter((x) => x.installed).map(fluidPkg)));
  }
  async function loadUpdates() { const r = await call("updates", { only: active() }).catch(() => null); if (r) { S.upd = r.packages.concat((S.fluid || []).filter((x) => x.update).map(fluidPkg)); S.updProblems = r.problems; } }
  async function loadFluid(check = true) {
    const l = await call("fluid", { check }).catch(() => null); if (!l) return;
    if (!check || l.some((x) => !x.problem)) S.fluid = l; else { S.fluid ||= l; S.fluidWhy = l[0].problem; return; }
    S.fluidWhy = ""; if (S.inst) setInstalled(S.inst.filter((p) => p.source !== "fluid").concat(l.filter((x) => x.installed).map(fluidPkg)));
    if (S.upd) S.upd = S.upd.filter((p) => p.source !== "fluid").concat(l.filter((x) => x.update).map(fluidPkg));
    l.forEach((x) => card(fluidPkg(x)));
  }
  const keep = (c) => !(S.set.foss && c.foss === false);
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
  const local = {}; // path to data address
  function icon(c, s) {
    const z = s ? ` style="--s:${s}px"` : "", i = c.icon || "";
    if (/^https:\/\/(dl\.flathub\.org|f-droid\.org|apt\.izzysoft\.de)\//.test(i)) return `<span class="ic web"${z}><img src="${esc(i)}" alt="" loading="lazy" data-fall="${esc(c.key || "")}"></span>`;
    if (i.startsWith("fluid/")) return `<span class="ic img"${z}><img src="${esc(i)}" alt=""></span>`;
    if (i.startsWith("/") && local[i] !== "") return `<span class="ic loc"${z}><img ${local[i] ? `src="${local[i]}"` : `data-p="${esc(i)}"`} alt="" data-fall="${esc(c.key || "")}"></span>`;
    if (i.startsWith("web:")) return `<span class="ic letter"${s ? ` style="--s:${s}px;` : ' style="'}--c1:color-mix(in srgb,#${i.slice(4)} 82%,#fff);--c2:#${i.slice(4)}"><b>${esc([...c.name][0].toUpperCase())}</b></span>`;
    const h = [...(c.name || "x")].reduce((n, x) => (n * 31 + x.charCodeAt(0)) >>> 0, 7), k = Object.values(C)[h % 11], t = TYPES[c.type] || TYPES.app, [a, b, f] = c.type === "cli" ? ["#333c50", "#12161f", k[0]] : c.type === "package" ? ["#ffffff", "#dde3ec", "#8a5a2c"] : [k[0], k[1], "#fff"];
    return `<span class="ic none" style="--c1:${a};--c2:${b};--gi:${f};${s ? `--s:${s}px` : ""}"><svg viewBox="0 0 24 24">${GLYPHS[t[1]]}</svg></span>`;
  }
  const see = new IntersectionObserver((e) => e.forEach(async (x) => { if (!x.isIntersecting) return; see.unobserve(x.target); const p = x.target.dataset.p; if (!p) return; local[p] ??= await invoke("app_icon", { path: p }).catch(() => ""); if (local[p]) x.target.src = local[p]; else fall(x.target); }), { rootMargin: "300px" });
  function fall(img) { const w = img.closest(".ic"), c = REG[img.dataset.fall] || { name: img.dataset.fall || "x", type: "app" }; if (!w) return; const d = document.createElement("div"); d.innerHTML = icon({ ...c, icon: "" }); d.firstChild.style.setProperty("--s", w.style.getPropertyValue("--s") || ""); w.replaceWith(d.firstChild); }
  document.addEventListener("error", (e) => { if (e.target.tagName === "IMG" && "fall" in e.target.dataset) fall(e.target); else if (e.target.closest?.(".shots")) e.target.closest("figure").remove(); }, true);
  const tile = (gl, c, s = 32) => `<span class="ic tl" style="--c1:${C[c][0]};--c2:${C[c][1]};--s:${s}px"><svg viewBox="0 0 24 24">${GLYPHS[gl]}</svg></span>`;
  const stile = (id, z = 32) => tile(...(LOOK[id] || "box ink").split(" "), z);

  return { T, $, app, root, invoke, call, esc, g, num, size, ago, plain, C, TYPES, KINDS, LOOK, ABOUT, PLANNED, CATS, S, REG, keyOf, card, src, enabled, active, rank, own, best, updOf, setInstalled, fluidPkg, loadInstalled, loadUpdates, loadFluid, loadDroid, list, keep, save, saveCats, icon, see, tile, stile };
})();
