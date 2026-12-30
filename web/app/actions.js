// FluidStore's window, part 5: what buttons do, changes and their progress, and starting up.
"use strict";
(() => {
  const { T, $, app, root, invoke, call, esc, S, REG, keyOf, card, src, enabled, active, rank, own, best, updOf, render, droid, ours, covers, themes, P } = FS;
  const cur = () => S.stack[S.stack.length - 1], word = { setup: "Setting up", install: "Getting", update: "Updating", remove: "Removing", "update-all": "Updating", refresh: "Refreshing", play: "Adding Google Play to", number: "Asking" };

  // ---- messages ----
  let tt, undoFn = null;
  FS.showToast = () => { const n = $(".toast", app); if (!n || !S.toast) return; n.hidden = false; n.innerHTML = `<span>${esc(S.toast)}</span>${undoFn ? `<button data-a="undo">${undoFn.label || "Undo"}</button>` : ""}`; };
  function toast(m, undo) { undoFn = undo || null; S.toast = m; FS.showToast(); clearTimeout(tt); tt = setTimeout(() => { S.toast = null; undoFn = null; const n = $(".toast", app); if (n) n.hidden = true; }, 6500); }
  const oops = (e) => { call("log_add", { text: String(e) }).catch(() => {}); toast(String(e), Object.assign(() => A.log(), { label: "Log" })); };
  addEventListener("error", (e) => e.message && call("log_add", { text: `${e.message} ${(e.filename || "").split("/").pop()}:${e.lineno}` }).catch(() => {}));
  addEventListener("unhandledrejection", (e) => call("log_add", { text: String(e.reason?.stack || e.reason) }).catch(() => {}));

  // ---- changes ----
  let count = 0; const waiting = {}, upd_ = (j) => ["update", "update-all"].includes(j.action);
  /** Starts one change and resolves when it is over: "done", "stopped" or "failed". */
  function run(action, p, c, more = {}) {
    if (p.source === "web" && action === "install" && FS.webBy()) more = { browser: FS.webBy(), ...more };
    if (c && FS.jobOf(c)) return Promise.resolve("busy");
    const job = `j${++count}`, name = c?.name || p.name || src(p.source).name; if (c) delete S.fail[c.key];
    S.jobs[job] = { job, source: p.source, id: p.id, name, word: word[action], action, percent: null, step: "", all: action === "update-all", with: more.with, ids: more.ids };
    if (upd_(S.jobs[job])) { if (!S.batch || !FS.ui.updating().some((j) => j.job !== job)) S.batch = { n: 0, d: 0 }; S.batch.n += S.jobs[job].count = more.ids?.length || (action === "update-all" ? FS.ui.covered(S.jobs[job]).filter((x) => !Object.values(S.jobs).some((j) => j.job !== job && upd_(j) && !j.all && covers(j, x))).length : 1) || 1; }
    S.outs[job] = { job, source: p.source, id: p.id, key: c?.key || "", icon: c ? "" : p.source, name: more.with ? more.with.map((x) => src(x).name).join(" and ") : name, action, text: "", state: "", why: "" }; for (const k of Object.keys(S.outs).slice(0, -30)) if (!S.jobs[k]) delete S.outs[k];
    const icon = p.source === "fluid" ? fluidIcon(p.id) : Promise.resolve(p.source === "web" ? (["install", "update"].includes(action) ? siteIcon(c || p, p) : "") : "");
    const asks = FS.phone() && ["install", "update"].includes(action); if (asks) { S.jobs[job].wait = { action, p, more }; S.jobs[job].step = "Waiting for your permission"; }
    Promise.all([icon, !asks || permit()]).then(([i, yes]) => { const j = S.jobs[job]; if (!j) return; if (!yes) return over({ job, state: "stopped" }); if (j.stopping) return over({ job, state: "stopped" }); if (j.wait) { delete j.wait; j.step = ""; } return invoke("job", { args: { job, source: p.source, action, id: p.id || "", origin: p.origin || "", ...more, name, icon: i } }); }).catch((e) => over({ job, state: "failed", why: String(e) }));
    if (c) paint(c); if (S.jobs[job]?.all || cur().v === "activity") render(1);
    return new Promise((ok) => (waiting[job] = ok));
  }
  /** Android has one switch that lets FluidStore install apps. Everything that needs it waits for one answer. */
  let asking = null, answer = null;
  const permit = () => asking ||= (async () => { if (await call("may_install").catch(() => true)) return true; S.permitOff = 0; S.sheet = "permit"; render(1); const t = setInterval(() => S.sheet !== "permit" && permitted(false), 300); return new Promise((ok) => (answer = (v) => { clearInterval(t); ok(v); })); })().then((v) => { asking = answer = null; return v; });
  const permitted = (v) => { if (!answer) return; answer(v); if (S.set.resume) { delete S.set.resume; FS.save(); } };
  /** Some phones close an app when its switch changes. What was waiting is written down and goes on after. */
  async function carryOn() { const r = S.set.resume; if (!r) return; delete S.set.resume; FS.save(); if (!FS.phone() || Date.now() - r.t > 9e5 || !await call("may_install").catch(() => false)) return; toast("Thanks. Carrying on where you left off"); for (const x of r.l) run(x.action, x.p, REG[keyOf(x.p)] || card(x.p), x.more); }
  /** The finished icon that comes with FluidStore, or a drawn one for a site that offers none of its own. */
  const siteIcon = async (c, p) => { const i = c.icon || p.icon || ""; if (!i.startsWith("sites/")) return letterIcon(c, p); try { const b = await (await fetch(i)).blob(); return await new Promise((ok, no) => { const f = new FileReader(); f.onload = () => ok(f.result); f.onerror = no; f.readAsDataURL(b); }); } catch { return letterIcon(c, p); } };
  const letterIcon = (c, p) => { const k = /^web:[0-9a-f]{6}$/.test(p.icon || "") ? "#" + p.icon.slice(4) : "#1062e6"; return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><rect x="4" y="4" width="120" height="120" rx="28" fill="${k}"/><text x="64" y="88" font-family="sans-serif" font-size="68" font-weight="700" text-anchor="middle" fill="#fff">${esc([...c.name][0].toUpperCase())}</text></svg>`; };
  /** Only used when the icon inside the download can't be read. */
  const fluidIcon = async (id) => { try { const i = FS.fluidPkg({ app: { id } }).icon; if (!i) return ""; const r = await fetch(i); if (i.endsWith(".svg")) { const t = await r.text(); return t.slice(Math.max(0, t.indexOf("<svg"))); } const b = await r.blob(), u = await new Promise((ok) => { const f = new FileReader(); f.onload = () => ok(f.result); f.readAsDataURL(b); }); return `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 256 256"><image width="256" height="256" xlink:href="${u}"/></svg>`; } catch { return ""; } };
  function paint(c) { app.querySelectorAll("[data-get]").forEach((n) => { if (n.dataset.get !== c.key) return; const b = n.querySelector(".get"), v = n.querySelector(".ring .v"), j = FS.jobOf(c); if (!b) return; if (j && !j.all && v && j.percent != null) { v.setAttribute("stroke-dashoffset", 88 - j.percent * .88); v.parentNode.classList.remove("wait"); return; } if (j && v) return; const t = document.createElement("div"), had = document.activeElement === b; t.innerHTML = FS.get(c, n.dataset.pri); b.replaceWith(t.firstChild); if (had) n.querySelector(".get")?.focus({ preventScroll: true }); }); }
  function over(e) {
    const j = S.jobs[e.job]; if (!j) return; const was = S.upd; if (e.state === "done" && (j.all || j.ids)) S.upd = S.upd?.filter((p) => !covers(j, p)); delete S.jobs[e.job]; if (upd_(j) && S.batch) S.batch.d += j.count || 1; S.result = e.result; const c = Object.values(REG).find((c) => c.from.some((p) => p.source === j.source && p.id === j.id));
    const o = S.outs[e.job]; if (o) { o.state = e.state; o.why = e.why || ""; if (e.state === "done" && was !== S.upd) o.name += `, ${was.length - S.upd.length} update${was.length - S.upd.length === 1 ? "" : "s"}`; }
    if (e.state === "failed") { if (c && !j.all) S.fail[c.key] = e.why; if (j.all || !c) S.updFail = e.why; toast(`${j.name}: ${e.why}`, Object.assign(() => A.log(), { label: "Log" })); }
    if (e.state === "stopped" && !j.quiet) toast("Stopped"); if (e.state === "stopped" && j.quiet === 2 && o) o.hide = 1;
    if (e.result?.left && j.action === "remove") S.left = 1; if (e.result?.left && j.action === "update") toast(`${j.name} is its own app now. Drag its old gray icon off your home screen`); if (e.state === "done" && c && !j.ids) { settle(j, c, e.result); if (j.source === "web") FS.webFacts(c.key).then(() => !S.sheet && render(1)); if (j.action === "install") { S.pop = c.key; setTimeout(() => (S.pop = ""), 700); } }
    waiting[e.job]?.(e.state); delete waiting[e.job]; later(); render(1);
  }
  /** Shows the result right away. The full look through every source follows a moment later. */
  function settle(j, c, r) {
    const p = c.from.find((p) => p.source === j.source && p.id === j.id), k = keyOf(p), u = updOf(p);
    if (j.action === "install") FS.setInstalled([...(S.inst || []).filter((x) => keyOf(x) !== k), { ...p, name: c.name, type: c.type, icon: p.icon || c.icon, version: r?.version || p.version || "", opens: ours(p.source) || (S.about.os === "windows" && c.type !== "cli") || p.source === "flatpak" }]);
    if (j.action === "remove") FS.setInstalled((S.inst || []).filter((x) => keyOf(x) !== k));
    if (u) { S.upd = S.upd.filter((x) => keyOf(x) !== k); if (j.action === "update" && S.instMap[k]) S.instMap[k].version = r?.version || u.new_version; }
    if (p.source === "fluid" && S.fluid) { const f = S.fluid.find((x) => x.app.id === p.id); if (f) { f.installed = j.action !== "remove"; f.update = false; if (f.installed) f.app.version = r?.version || f.app.new_version; else f.app.version = ""; } }
  }
  let lt; const later = () => { clearTimeout(lt); lt = setTimeout(async () => { if (Object.keys(S.jobs).length) return later(); await FS.loadFluid(false).then(() => refluid()); await Promise.all([FS.loadInstalled(), S.upd && FS.loadUpdates(), loadKept(), about()]); if (S.sheet) return; render(1); }, 1200); };
  const about = async () => { S.about = await call("about").catch(() => S.about); };
  const loadKept = async () => { const d = await call("load").catch(() => null); if (d) S.history = d.history; };
  let ft = 0; const refluid = async () => { if (Date.now() - ft > 6e4) { ft = Date.now(); await FS.loadFluid(true); } };
  T.event.listen("job", ({ payload: e }) => {
    const j = S.jobs[e.job]; if (!j) return; if (e.state !== "running") return over(e);
    // A stop can arrive before the change has begun, so it is repeated. An administrator's change that did begin goes on.
    if (e.out || (e.step && e.step !== "Waiting for its turn")) j.begun = 1;
    if (j.stopping) { if (FS.ui.canStop(j) || FS.ui.waits(j)) call("stop", { job: e.job }); else j.stopping = 0; }
    const began = j.begun && !j.told, moved = e.step && e.step !== j.step; if (began) j.told = 1;
    if (!j.stopping) { j.percent = e.percent ?? j.percent; j.step = e.step || j.step; }
    // The next in line starts, or another catalog of Android apps has been read.
    if (began && upd_(j) && ["updates", "library"].includes(cur().v) && !S.sheet) render(1);
    if (moved && droid(j.source) && !j.id) FS.loadDroid().then(() => ["today", "apps", "games", "android"].includes(cur().v) && !S.sheet && render(1));
    const o = S.outs[e.job]; if (o && e.out) { o.text = (o.text + e.out).slice(-2e5); app.querySelectorAll(`[data-out="${j.job}"]`).forEach((n) => { const low = n.scrollHeight - n.scrollTop - n.clientHeight < 40; if (n.textContent.length > 2.4e5 || n.textContent === "Nothing printed yet") n.textContent = o.text; else n.append(e.out); if (low) n.scrollTop = n.scrollHeight; }); } const c = Object.values(REG).find((c) => c.from.some((p) => p.source === j.source && p.id === j.id)); if (c) paint(c);
    app.querySelectorAll(`[data-step="${j.job}"]`).forEach((n) => (n.textContent = j.step || "Working")); app.querySelectorAll(`[data-bar="${j.job}"] i`).forEach((n) => { n.style.width = (j.percent ?? 30) + "%"; n.parentNode.classList.toggle("wait", j.percent == null); }); app.querySelectorAll(`[data-pct="${j.job}"]`).forEach((n) => (n.textContent = j.percent != null ? j.percent + "%" : ""));
  });

  // ---- moving around ----
  const need = { today: ["trending", "recently-added", "game", "office"], apps: ["popular", "recently-updated"], games: ["game"] };
  const web = async () => { S.lists.web ||= { l: (await call("web").catch(() => [])).map(card), page: 1, end: true }; };
  /** Add-ons are searched and sorted by their store, so every change of a filter asks again. */
  let an = 0; async function addons(more) { S.addons ||= await call("addons").catch(() => null); if (!S.about.desktop || !FS.enabled(S.about.desktop)) return; const n = ++an, f = S.f, L = more && S.addl ? S.addl : { l: [], page: 0 }; L.busy = 1; L.why = ""; if (!more) S.addl = null; if (more && cur().v === "addons") render(1); try { const l = (await call("addons_list", { group: f.g || "", sort: f.sort || "", q: (f.lq || "").trim(), page: L.page + 1 })).map(card); if (n !== an) return; const seen = new Set(L.l.map((c) => c.key)); L.l.push(...l.filter((c) => !seen.has(c.key))); L.page++; L.end = l.length < 12; } catch (e) { if (n !== an) return; L.why = String(e); } L.busy = 0; S.addl = L; if (cur().v === "addons") render(1); }
  /** What Today shows from everything besides Flathub. Asked again whenever a source comes or goes. */
  let fn = 0; async function feed() { const n = ++fn, l = await call("feed", { only: active() }).catch(() => null); if (n !== fn || !l) return; S.feed = l.map((x) => ({ ...x, apps: x.apps.map(card) })); if (["today", "android", "apps"].includes(cur().v) && !S.sheet) render(1); }
  FS.feed = feed;
  /** Someone switched an Android store on or off: get its list right away, once, however many they press. */
  let ct, due_ = []; function collect(x) {
    due_ = due_.filter((q) => q.id !== x.id); if (x.on) due_.push(x); clearTimeout(ct);
    ct = setTimeout(async () => {
      if (Object.values(S.jobs).some((j) => droid(j.source) && !j.id)) return collect(x); const l = due_; due_ = [];
      if (l.length) { if (await A.droidjob("refresh") !== "done") return toast("That store's list didn't arrive. Try again in a moment"); } else await FS.loadDroid();
      const n = await Promise.all(l.map((q) => call("android", { src: q.id === "fdroid" ? q.id : "droid-" + q.id }).then((d) => d.groups[0]?.all || 0).catch(() => 0))), all = n.reduce((a, b) => a + b, 0);
      if (l.length) toast(all ? `${FS.num(all)} app${all === 1 ? "" : "s"} from ${l.length === 1 ? l[0].name : l.length + " stores"}` : `${l.length === 1 ? l[0].name + " has" : "Those stores have"} nothing that runs here`, l.length === 1 && all ? Object.assign(() => A.store(l[0].id === "fdroid" ? "fdroid" : "droid-" + l[0].id), { label: "Show" }) : null);
      S.lists = FS.phone() ? {} : S.lists; if (FS.phone()) loadFor(cur()); feed(); FS.loadInstalled().then(() => render(1));
    }, 900);
  }
  /** All apps of one store, not only the few the front page shows. */
  let on_ = 0; async function ofStore() { const n = ++on_, src_ = S.f.src, g_ = S.f.g || ""; if (!src_) return; const d = await call("android", { src: src_, group: g_ }).catch(() => null); if (n !== on_ || !d) return; S.droidof = { key: src_ + "|" + g_, l: (d.groups[0]?.apps || []).map(card) }; render(1); }
  let dn = 0; async function droidFind(q) { const n = ++dn, d = await call("android", { q }).catch(() => null); if (n !== dn || !d) return; S.droidq = { q, l: (d.groups[0]?.apps || []).map(card) }; if (["android", "apps", "games"].includes(cur().v)) render(1); }
  async function loadFor(e) {
    if (FS.arrive?.[e.v]) return FS.arrive[e.v](e);
    if (FS.phone() && ["games", "today"].includes(e.v) && !S.droid?.groups.length && !S.lists.web || e.v === "apps" && !S.lists.web) web().then(() => !S.sheet && render(1));
    if (e.v === "android") { const had = S.droid; await FS.loadDroid(); if (cur().v === "android") render(1); if (S.droid?.ready && !S.droid.apps && !had?.asked && !FS.phone()) { S.droid.asked = 1; A.droidlist(); } }
    if (FS.phone() && e.v === "games" && S.droid?.groups.length && !S.droid.groups.find((x) => x.group === "Games")?.full) return FS.loadDroid("Games").then(() => cur().v === "games" && render(1));
    if (FS.phone() && e.v === "apps") return;
    if (e.v === "today" && !S.feed) feed();
    if (e.v === "remote") { try { S.remoteof = { id: e.id, l: (await call("remote_apps", { name: e.id })).map(card) }; } catch (x) { S.remoteof = { id: e.id, l: [], why: String(x) }; } if (cur().v === "remote") render(1); return; }
    if (e.v === "web" && !S.lists.web) { await web(); if (cur().v === "web") render(1); }
    if (e.v === "tools" && !S.tools) { S.tools = (await call("tools").catch(() => [])).map(card); if (cur().v === "tools") render(1); }
    if (e.v === "addons" && !S.addl) addons();
    const names = need[e.v] || (e.v === "list" ? [e.id] : []);
    if (e.v === "today" && !S.pick) { const d = new Date(), day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; call("pick", { day }).then((v) => { if (v.id) { S.pick = card({ ...v, from: [{ source: v.source, id: v.id, origin: v.origin, name: v.name, summary: v.summary, type: v.type, icon: v.icon }] }); S.page[S.pick.key] = { v }; if (cur().v === "today") render(1); } }).catch(() => {}); }
    const todo = names.filter((n) => !S.lists[n]?.page && !S.lists[n]?.busy); await Promise.all(todo.map((n) => FS.list(n)));
    if (todo.length && cur().v === e.v && !S.sheet) render(1);
    if (e.v === "app") { const c = REG[e.id]; FS.loadReach(c); loadApp(c).then(() => c && FS.loadReach(c)); } if (e.v === "source" && e.id === "flatpak") remotes().then(() => render(1));
  }
  FS.more = async (id) => { const L = S.lists[id], n = L.l.length; await FS.list(id, L.page + 1); if (cur().id === id && L.l.length > n) render(1); };
  /** Finds the same app in every other source, once. Two askers share one search. */
  function copies(c) {
    return (c.looking ||= (async () => {
      const r = await call("search", { q: c.name, only: active() }).catch(() => null); if (!r) { c.looking = null; return; } c.searched = true;
      for (const x of r.results) if (FS.plain(x.name) === FS.plain(c.name) && ["app", "game", "package"].includes(x.type)) for (const q of x.from) if (!c.from.some((y) => keyOf(y) === keyOf(q))) c.from.push(q);
    })());
  }
  async function loadApp(c) {
    if (!c || S.page[c.key]?.full) return; const p = own(c) || best(c) || c.from[0];
    if (!S.page[c.key]) { const v = await call("details", { source: p.source, id: p.id, origin: p.origin || "", flathub: c.flathub || "" }).catch((e) => ({ err: String(e) })); S.page[c.key] = { v: v.err ? {} : v, why: v.err && !/can't do that/.test(v.err) ? v.err : "" }; if (v.name && ["app", "game"].includes(v.type) && c.type === "package") c.type = v.type; c.dev ||= v.dev || ""; if (cur().id === c.key) render(1); }
    S.page[c.key].full = true;
    // The same app may be in other sources too. That takes a search, so it comes after the page.
    if (["app", "game"].includes(c.type) && !c.searched && !(ours(p.source) && p.source !== "fluid")) { S.copies = c.key; if (cur().id === c.key) render(1); await copies(c); S.copies = ""; if (cur().id === c.key && !S.sheet) render(1); }
  }
  const remotes = async () => { if (src("flatpak").ready) S.remotes = await call("remotes").catch(() => S.remotes || []); };
  const go = (e, tab) => { cur().f = S.f; if (tab) { S.stack = [e]; S.tab = tab; } else if (JSON.stringify([cur().v, cur().id]) !== JSON.stringify([e.v, e.id])) S.stack.push(e); S.sheet = null; S.sel = null; S.f = {}; if (e.v === "addons" && S.addl?.of) S.addl = null; render(); loadFor(e); };

  let sn = 0, sd;
  function search() {
    clearTimeout(sd); const q = S.q.trim(); if (!q || q.length < 2 || FS.asked(q) || /github\.com\/|^[\w-]+\/[\w.-]+$/.test(q)) return; if (S.res?.q === q) return;
    sd = setTimeout(async () => { const n = ++sn, r = await call("search", { q, only: active() }).catch((e) => ({ results: [], problems: [{ name: "Search", why: String(e) }] })); if (n !== sn) return; S.res = { q, l: r.results.map(card), problems: r.problems }; draw(); }, 280);
  }
  /** Looks for apps on GitHub: "name|" is everything of one person, "|words" is everyone's. */
  async function onGithub(v) {
    const i = v.indexOf("|"), user = v.slice(0, i), q = v.slice(i + 1).trim(), key = FS.hubKey(user, q);
    S.q = user ? `@${user}${q ? " " + q : ""}` : q; for (const n of ["q", "nq"]) if ($("#" + n, app)) $("#" + n, app).value = S.q;
    const h = S.hub = { key, busy: 1 }; if (cur().v !== "search") go({ v: "search" }, "search"); draw(); search();
    try { const r = await call("github_apps", { user, q }); Object.assign(h, r, { l: r.apps.map((p) => card(p.source === "fluid" ? FS.fluidPkg({ app: p, can: true }) : p)) }); } catch (e) { h.why = String(e); }
    h.busy = 0; if (S.hub === h) draw();
  }
  const draw = () => { const n = $("#sres", app); if (n) { n.innerHTML = FS.V.results(); FS.lazy(); } };
  /** Colors change with a soft blend. */
let bt; const theme = (soft) => {
    // Only plain CSS here. The browser's own page transitions crash WebKitGTK (WebKit bugs 321683 and 324730).
    clearTimeout(bt); if (!soft || S.set.motion === "Off") { root.classList.remove("blend"); themes.paint(); if (soft) render(1); return; }
    root.classList.add("blend"); render(1); void app.offsetWidth; themes.paint(); bt = setTimeout(() => root.classList.remove("blend"), 380);
  };
  const pickTheme = (id) => { if (S.set.theme === "system" && !S.first) { S.set[themes.get(id).dark ? "night" : "day"] = id; if (themes.now() !== id) toast(`${themes.get(id).n} comes on ${themes.get(id).dark ? "in the dark" : "by day"}`); } else S.set.theme = id; FS.save(); theme(1); };
  const editing = () => themes.mine(themes.now());
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => { theme(); render(1); });
  async function reload() { S.lists = {}; S.pick = null; S.online = true; render(1); await loadFor(cur()); }
  async function checkAll() {
    if (S.checking) return; S.checking = true; render(1); ft = 0; await refluid(); await FS.loadInstalled(); await FS.loadUpdates(); render(1);
    if (S.droid?.ready && S.droid.apps) await run("refresh", { source: "fdroid", name: "Android apps" }).then(() => FS.loadUpdates()); await selfCheck(); S.set.checked = Date.now() / 1000; FS.save(); S.checking = false; render(1); byItself();
  }
  /** Installs what the person said may install alone. Nothing here ever needs a password. */
  async function byItself() {
    if (FS.phone() && !await call("may_install").catch(() => true)) return;
    const l = (S.upd || []).filter((p) => FS.quiet(p.source) && (S.set.auto === "install" || S.set.keep.includes(keyOf(p))) && !FS.jobOf(card(p))); if (!l.length) return;
    toast(`Updating ${l.length === 1 ? l[0].name : l.length + " apps"} by itself`); l.forEach((p) => run("update", S.instMap[keyOf(p)] || p, card(p)));
  }
  const due = () => S.set.every > 0 && Date.now() / 1000 - S.set.checked > S.set.every * 3600 * .9;
  setInterval(() => { if (due() && !S.first && !Object.keys(S.jobs).length) checkAll(); }, 6e5);
  const schedule = () => call("schedule", { on: !!S.set.bg, every: S.set.every }).catch((e) => { S.set.bg = false; FS.save(); oops(e); render(1); });
  const github = async (a = { do: "state" }) => { S.ghWhy = ""; try { S.gh = await call("github", a); if (a.do !== "state") { ft = 0; toast(a.do === "out" ? "GitHub is disconnected" : "GitHub is connected"); } } catch (e) { S.ghWhy = String(e); S.gh ||= { on: false }; } render(1); };
  async function selfCheck() { S.self = await invoke("update_check", { channel: "stable" }).catch((e) => ({ error: String(e) })); }
  const list = (v) => v.split("|").map((k) => REG[k]).filter(Boolean);

  /** Updates a few packages with as few password prompts as possible. */
  function updates(l) {
    const by = {}; l.forEach((p) => (by[p.source] ||= []).push(p)); const whole = (x) => by[x].length === S.upd.filter((p) => p.source === x).length && src(x).can.includes("updates");
    const pw = Object.keys(by).filter((x) => src(x).admin), all = pw.filter((x) => whole(x) || x === "pacman");
    if (all.length) run("update-all", all.length > 1 ? { source: "system", name: "System updates" } : { source: all[0], name: src(all[0]).name }, null, all.length > 1 ? { with: all } : {});
    for (const x in by) {
      if (all.includes(x)) continue;
      if (pw.includes(x) && by[x].length > 1) run("update", { source: x, id: by[x][0].id, name: `${by[x].length} from ${src(x).name}` }, null, { ids: by[x].map((p) => p.id) });
      // Each app on its own, so everyone can see which one runs and which ones wait. The shared parts go together.
      else if (x === "flatpak") { const one = by[x].filter((p) => p.type !== "package"), rest = by[x].filter((p) => p.type === "package"); one.forEach((p) => run("update", S.instMap[keyOf(p)] || p, REG[keyOf(p)] || card(p))); if (rest.length > 1 && whole(x)) run("update-all", { source: x, name: src(x).name }); else rest.forEach((p) => run("update", S.instMap[keyOf(p)] || p, REG[keyOf(p)] || card(p))); }
      else if (!pw.includes(x) && by[x].length > 1 && whole(x) && !["fluid", "link", "kde", "gnome", "fwupd"].includes(x) && !droid(x)) run("update-all", { source: x, name: src(x).name });
      else by[x].forEach((p) => run("update", S.instMap[keyOf(p)] || p, REG[keyOf(p)] || card(p)));
    }
  }
  const catalogOf = (id) => S.cats.find((x) => x.id === id);
  const getFrom = (cat, a) => { const c = REG[keyOf(a)] || card(a), p = c.from.find((x) => keyOf(x) === keyOf(a)) || a; if (own(c) || !FS.enabled(p.source)) return; return run("install", p, c, a.exact ? { exact: true, version: a.version, build: a.build || "" } : {}).then((x) => { if (x === "done" && cat.keep && !a.exact && !S.set.keep.includes(keyOf(a))) { S.set.keep.push(keyOf(a)); FS.save(); } if (x === "failed" && a.exact) S.fail[c.key] = `${S.fail[c.key] || ""} Version ${a.version} may be gone by now. Get on this page installs the newest one.`; return x; }); };
  const copy = async (t, m) => { try { await navigator.clipboard.writeText(t); } catch { const n = document.createElement("textarea"); n.value = t; app.append(n); n.select(); document.execCommand("copy"); n.remove(); } toast(m); };

  const A = {
    // filters and folded parts
    fcat: (v) => { S.f.cat = v; render(1); if (v && cur().v === "apps" && !S.lists[v]?.page) FS.list(v).then(() => render(1)); }, fgroup: (v) => { S.f.g = v; S.addl = null; render(1); addons(); }, addmore: () => addons(1), addre: () => { S.addl = null; render(1); addons(); }, cmore: () => { S.f.cn = (S.f.cn || 150) + 250; render(1); }, instty: (t) => { go({ v: "installed" }, "installed"); S.f.ty = t; render(1); },
    out: (j) => { const o = S.outs[j]; if (o) o.open = !o.open; render(1); }, outcopy: (j) => copy(S.outs[j]?.text || "", "Output copied"), outhide: () => { for (const o of Object.values(S.outs)) if (!S.jobs[o.job]) o.hide = 1; render(1); }, copycmd: (v) => copy(v, `Copied ${v}`),
    udet: async (k) => { S.f["u" + k] = !S.f["u" + k]; render(1); S.udet ||= {}; if (!S.f["u" + k] || S.udet[k]) return; const p = S.upd.find((x) => keyOf(x) === k), c = REG[k] || card(p), [v, pl] = await Promise.all([call("details", { source: p.source, id: p.id, origin: p.origin || "", flathub: c.flathub || "" }).catch(() => ({})), ours(p.source) ? null : call("plan", { source: p.source, id: p.id, action: "update" }).catch(() => null)]); S.udet[k] = { v, cmd: pl ? `${pl.admin && S.about.os !== "windows" ? "sudo " : ""}${pl.program} ${pl.args.join(" ")}` : "" }; render(1); },
    // Web apps need a browser. This gets one, and then the web app someone wanted in the first place.
    browser: async (k) => { S.br = { want: k, l: null, i: 0, why: "" }; S.sheet = "browser"; render(1); S.br.l = await call("browsers").catch(() => []); if (S.sheet === "browser") render(1); },
    brpick: (i) => { S.br.i = +i; render(1); },
    brgo: async () => {
      const b = S.br, p = b.l[b.i], c = card(p); b.busy = c.key; b.why = ""; const r = run("install", p, c); render(1); const x = await r; b.busy = "";
      if (x === "done") { await about(); if (S.about.browser) { if (S.sheet === "browser") S.sheet = null; render(1); toast(`${p.name} is ready`); if (b.want && REG[b.want]) run("install", REG[b.want].from[0], REG[b.want]); return; } b.why = `${p.name} is installed, but FluidStore doesn't see it yet. Close and open FluidStore once.`; }
      else if (x === "failed") b.why = S.fail[c.key] || "That didn't work."; if (S.sheet === "browser") render(1);
    },
    pickfile: (n) => { S.f.file = n; S.sheet = null; render(1); },
    // found on this computer
    foundon: (id) => { S.set.known = [...new Set([...(S.set.known || []), ...(id ? [id] : FS.found())])]; if (id) S.set.off = S.set.off.filter((x) => x !== id); S.res = null; FS.save(); feed(); render(1); toast(id ? `${src(id).name} is on` : "All of them are on"); FS.loadInstalled().then(() => S.upd && FS.loadUpdates()).then(() => render(1)); if (cur().v === "addons") addons(); }, foundoff: (id) => { S.set.known = [...new Set([...S.set.known, id])]; if (!S.set.off.includes(id)) S.set.off.push(id); FS.save(); render(1); toast(`${src(id).name} stays off. It's in Sources if you change your mind`); }, never: (id) => { S.set.no = [...new Set([...S.set.no, id])]; FS.save(); render(1); },
    // updates by themselves
    autoinst: () => { S.set.auto = S.set.auto === "install" ? "tell" : "install"; FS.save(); render(1); if (S.set.auto === "install" && !S.first) byItself(); }, bgtog: () => { if (!S.set.every) S.set.every = 24; S.set.bg = !S.set.bg; FS.save(); render(1); schedule(); }, everygo: () => { const n = Math.round(+$("#evn").value) * +$("#evu").value; if (!(n >= 1)) return $("#evn").focus(); S.set.every = Math.min(n, 1440); S.sheet = null; FS.save(); render(1); if (S.set.bg) schedule(); },
    keep: (k) => { const l = S.set.keep; S.set.keep = l.includes(k) ? l.filter((x) => x !== k) : [...l, k]; FS.save(); render(1); }, keepclear: () => { S.set.keep = []; FS.save(); render(1); },
    // colors
    sysfollow: () => { const n = themes.now(); if (S.set.theme === "system") S.set.theme = n; else { S.set[themes.get(n).dark ? "night" : "day"] = n; S.set.theme = "system"; } FS.save(); theme(1); },
    tnew: () => { const x = themes.get(themes.now()), id = "c" + Date.now(), c = { ...x.c }; if (S.set.accent) { c.accf = S.set.accent; c.acc = themes.readable(S.set.accent, x); S.set.accent = ""; } S.set.themes.push({ id, n: "My " + x.n.toLowerCase(), dark: x.dark, c }); pickTheme(id); }, tdel: (id) => { const x = themes.mine(id), old = { ...S.set, themes: [...S.set.themes] }; S.set.themes = S.set.themes.filter((t) => t.id !== id); for (const k of ["theme", "day", "night"]) if (S.set[k] === id) S.set[k] = k === "day" || !x.dark ? "light" : "dark"; FS.save(); theme(1); toast(`${x.n} was deleted`, () => { Object.assign(S.set, old); FS.save(); theme(1); }); }, tcopy: () => copy(themes.code(themes.get(themes.now())), "Theme copied. Send that line to anyone with FluidStore"),
    tpastego: () => { const x = themes.decode($("#tcode").value); if (!x) { S.f.tw = "That isn't a FluidStore theme."; return render(1); } const id = "c" + Date.now(); S.set.themes.push({ id, ...x }); S.sheet = null; pickTheme(id); }, rewiz: () => { S.first = true; S.wiz = 0; S.sheet = null; render(); },
    // Android stores
    repotog: (id) => { const x = S.droid.repos.find((q) => q.id === id); x.on = !x.on; render(1); call("repo_set", { id, on: x.on }).then(() => S.first || collect(x)).catch(oops); }, store: (v) => { go({ v: FS.phone() ? "apps" : "android" }, FS.phone() ? "apps" : "android"); if (v) { S.f.src = v; ofStore(); } render(1); }, remoteapps: (n) => go({ v: "remote", id: n }), repogo: async () => { try { const x = await call("repo_add", { url: $("#ra").value }); S.f.raw = ""; await FS.loadDroid(); S.sheet = null; collect(x); } catch (e) { S.f.raw = String(e); render(1); } }, reporm: (id) => call("repo_remove", { id }).then(() => FS.loadDroid()).then(() => { toast("The repository was removed"); feed(); render(1); }).catch(oops),
    playset: () => { S.sheet = null; if (cur().v !== "android") go({ v: "android" }); A.droidjob("play").then((x) => x === "done" && (S.sheet = "playid", render(1))); }, playopen: () => { toast("Opening Google Play"); call("play_open", { id: "com.android.vending" }).catch(oops); }, playq: (q) => { toast("Opening Google Play"); call("play_open", { q }).catch(oops); }, playqgo: () => { const q = $("#pyq").value.trim(); if (!q) return $("#pyq").focus(); S.sheet = null; render(1); A.playq(q); }, playnum: async () => { S.playBusy = 1; const x = await A.droidjob("number"); S.playBusy = 0; if (x === "done") S.playId = S.result?.number || ""; S.sheet = "playid"; render(1); },
    // a catalog of everything here
    snapk: (k) => { S.f.snap.name = $("#snn").value; S.f.snap[k] = !S.f.snap[k]; render(1); }, snapm: (v) => { S.f.snap.name = $("#snn").value; S.f.snap.mode = v; render(1); },
    snapgo: async () => {
      const m = S.f.snap, l = P.snapApps(), exact = m.mode === "exact"; m.name = $("#snn").value.trim() || "Everything on my computer"; S.f.snapbusy = 1; render(1);
      const b = exact ? await call("snapshot", { ids: l.filter((p) => p.source === "flatpak").map((p) => p.id) }).catch(() => ({})) : {};
      const apps = l.map((p) => { const a = slim(REG[keyOf(p)] || card(p)); Object.assign(a, { source: p.source, id: p.id, origin: p.origin || undefined }); if (exact && p.version && P.exactable(p) && (p.source !== "flatpak" || b[p.id])) Object.assign(a, { exact: true, version: p.version, build: b[p.id] || undefined }); return a; }), id = "c" + Date.now();
      S.cats.push({ id, name: m.name, by: "", apps, keep: !exact }); FS.saveCats(); S.f = {}; S.sheet = null; go({ v: "catalog", id }); toast("Save it as a file to take it to another computer");
    },
    getcat: async (id) => { const c = catalogOf(id), l = c.apps.filter((a) => { const x = REG[keyOf(a)] || card(a); return !own(x) && FS.enabled(a.source); }); toast(`Getting ${l.length} app${l.length === 1 ? "" : "s"}`); const x = await Promise.all(l.map((a) => getFrom(c, a))), bad = x.filter((y) => y === "failed").length; if (bad) toast(`${x.length - bad} are here, ${bad} didn't work. They say why in the list`); }, getex: (v) => { const [id, k] = v.split("|"), c = catalogOf(id); getFrom(c, c.apps.find((a) => (REG[keyOf(a)] || card(a)).key === k)); }, catkeep: (id) => { const c = catalogOf(id); if (!c.keep && c.apps.some((a) => a.exact)) return toast("Exact versions stay as they are. Press Use newest instead first"); c.keep = !c.keep; const k = c.apps.map(keyOf), here = k.filter((x) => S.instMap[x]); S.set.keep = c.keep ? [...new Set([...S.set.keep, ...here])] : S.set.keep.filter((x) => !k.includes(x)); FS.save(); FS.saveCats(); render(1); }, catnew: (id) => { const c = catalogOf(id), old = c.apps; c.apps = c.apps.map(({ exact, version, build, ...a }) => a); FS.saveCats(); render(1); toast("They come as the newest version now", () => { c.apps = old; FS.saveCats(); render(1); }); },
    // GitHub
    ghtoken: () => { const t = $("#ght").value.trim(); if (!t) return $("#ght").focus(); github({ do: "token", token: t }); }, ghtool: () => github({ do: "tool" }), ghout: () => github({ do: "out" }),
    tab: (v) => { go({ v }, v); if (v === "search") $("#q", app)?.focus(); }, root: (v) => { S.sec = ""; go({ v }, v); }, go: (v) => { if (v === "settings") S.sec = ""; go({ v }); }, swap: (v) => { S.stack[S.stack.length - 1] = { v }; if (S.stack.length === 1) S.tab = v; S.f = {}; render(); },
    back: () => { if (S.stack.length < 2) return; S.stack.pop(); cur().back = 1; S.sheet = null; S.sel = null; S.f = cur().f || {}; render(); }, app: (id) => go({ v: "app", id }), manage: (k) => { const p = S.instMap[k], c = REG[k] || (p && card(p)); if (c) go({ v: "app", id: c.key, k }); }, source: (id) => go({ v: "source", id }), catalog: (id) => go({ v: "catalog", id }),
    list: (id) => go({ v: "list", id, t: FS.CATS.find((c) => c[0] === id)?.[1] || { popular: "Popular", trending: "Catching on", "recently-added": "New arrivals", "recently-updated": "Recently updated", game: "Games" }[id] }), instsrc: (id) => { go({ v: "installed" }); S.f.src = id; render(1); },
    get: async (k) => {
      const c = REG[k]; if (c?.type === "web" && !own(c) && FS.needBrowser()) return A.browser(k); if (c?.type === "web" && !own(c) && FS.webSheet()) { S.sheet = FS.webSheet() + ":" + k; return render(1); } const p = best(c); if (!p) return;
      if (c.files > 1 && !S.f.file && cur().v !== "app") return A.app(k); // Several variants: its page shows them.
      // Several ways to install it: the person chooses. Only one: it starts right away.
      if (S.set.ask && ["app", "game", "package", "cli", "android"].includes(c.type) && !["fluid", "link", "web", "kde", "gnome"].includes(p.source)) {
        if (!c.searched && !["cli", "android"].includes(c.type)) { S.finding = k; paint(c); await copies(c); if (S.finding !== k) return; S.finding = ""; paint(c); }
        if (c.from.filter((q) => enabled(q.source)).length > 1) { S.sheet = "src:" + k; return render(1); }
      }
      run("install", best(c), c, S.f.file ? { file: S.f.file } : {});
    }, nofind: () => { const c = REG[S.finding]; S.finding = ""; if (c) paint(c); }, update: (k) => { const p = S.instMap[k], c = Object.values(REG).find((c) => c.from.some((x) => keyOf(x) === k)) || (p && card(p)); S.sheet = null; if (p && c) { if (S.drawn) render(1); run("update", p, c); } },
    open: (k) => { const p = S.instMap[k]; if (!p) return; if (S.sheet) { S.sheet = null; render(1); } if (!p.opens) return A.manage(k); if (["kde", "gnome"].includes(p.source)) return call("use", { source: p.source, id: p.id }).then((m) => toast(m)).catch(oops); toast(`Opening ${p.name}`); call("open", { source: p.source, id: p.id, name: p.name }).catch(oops); },
    stop: (id) => { const j = S.jobs[id]; if (!j || j.stopping) return; if (j.wait) return over({ job: id, state: "stopped" }); j.stopping = 1; j.percent = null; j.step = "Stopping"; call("stop", { job: id }); render(1); },
    permitgo: async () => { S.set.resume = { t: Date.now(), l: Object.values(S.jobs).filter((j) => j.wait).map((j) => j.wait) }; FS.save(); let on = false; try { on = await call("allow_install"); } catch (e) { S.permitWhy = String(e); } if (on) { S.sheet = null; permitted(true); } else { S.permitOff = 1; delete S.set.resume; FS.save(); } render(1); }, choose: (v) => { const [k, to] = v.split("|"), c = REG[k], o = own(c), p = c.from.find((x) => keyOf(x) === to); if (o && keyOf(o) === to) return A.close(); if (o) { S.sheet = `swap:${v}`; return render(1); } S.sheet = null; render(1); run("install", p, c); },
    swapgo: async (v) => { const [k, to] = v.split("|"), c = REG[k], o = own(c), p = c.from.find((x) => keyOf(x) === to); S.sheet = null; render(1); if (await run("install", p, c) === "done" && await run("remove", o, c) === "done") toast(`${c.name} now comes from ${src(p.source).name}`); },
    remove: (k) => { const p = S.instMap[k], c = REG[k] || card(p), purge = !!S.f.purge; S.sheet = null; S.f.purge = 0; if (cur().v === "app" && FS.ui.foreign(c)) S.stack.pop(); render(1); run("remove", p, c, { purge }).then((r) => r === "done" && toast(`${p.name} was removed${S.left ? (S.left = 0, ". Now drag its icon off your home screen") : ""}`, purge ? null : () => p.source === "web" ? A.get(k) : run("install", p, c))); },
    /** Drops every update that waits, and stops the ones that run where that can't break anything. */
    stopall: () => {
      const l = FS.ui.updating(), stay = [];
      l.forEach((j) => { const q = FS.ui.waits(j); if (!q && !FS.ui.canStop(j)) return stay.push(j); if (!j.stopping) { j.quiet = q ? 2 : 1; A.stop(j.job); } });
      const n = stay.map((j) => j.with ? j.with.map((s) => src(s).name).join(" and ") : j.name).join(" and ");
      toast(stay.length ? `${l.length > stay.length ? "The rest is canceled. " : ""}${n} already started and can't be stopped safely` : "Updates canceled"); render(1);
    },
    updall: () => {
      S.sheet = null; if (!S.upd?.length) return toast("Everything is current"); if (cur().v !== "updates") go({ v: "updates" }); updates(S.upd); render(1);
    },
    updsome: (v) => { const k = v.split("|"); updates((S.upd || []).filter((p) => k.includes(keyOf(p)))); render(1); }, getall: (v) => { const l = list(v); l.forEach((c) => { const p = best(c); if (p && !own(c)) run("install", p, c); }); toast(`Getting ${l.length} app${l.length === 1 ? "" : "s"}`); },
    refresh: (s) => run("refresh", { source: s, name: src(s).name + "'s list" }).then((r) => { if (r === "done") { toast(`${src(s).name}'s list is fresh`); checkAll(); } }), check: checkAll, unfail: (k) => { delete S.fail[k]; render(1); }, reload, refluid: () => { ft = 0; refluid().then(() => render(1)); }, more: (i) => { S.f["x" + i] = 1; render(1); }, unfold: (k) => { S.f[k] = !S.f[k]; render(1); },
    hold: (k) => { const p = S.instMap[k], on = !p.held; call("hold", { source: p.source, id: p.id, on }).then(() => { p.held = on; toast(on ? `${p.name} stays on this version` : `${p.name} gets updates again`); if (on) S.upd = S.upd?.filter((x) => keyOf(x) !== k); else FS.loadUpdates().then(() => render(1)); render(1); }).catch(oops); },
    sheet: (k) => { S.sheet = k; if (k !== "addlink") S.look = null; render(1); }, close: () => { S.sheet = null; render(1); }, undo: () => { const f = undoFn; undoFn = null; S.toast = null; const n = $(".toast", app); if (n) n.hidden = true; f?.(); }, undoh: (i) => { const h = S.history[i], c = REG[h.source + ":" + h.id] || card({ source: h.source, id: h.id, name: h.name, type: "app" }); if (h.what === "Installed") { const p = S.instMap[h.source + ":" + h.id]; if (!p) return toast(`${h.name} isn't installed any more`); S.sheet = "rm:" + keyOf(p); return render(1); } run("install", c.from[0], c); render(1); },
    srctog: (id) => { const o = S.set.off, on = o.includes(id); S.set.off = on ? o.filter((x) => x !== id) : [...o, id]; if (S.set.known) S.set.known = [...new Set([...S.set.known, id])]; S.res = null; FS.save(); render(1); if (!S.first) { feed(); toast(`${src(id).name} is ${on ? "on" : "off. Apps you got from it stay"}`); FS.loadInstalled().then(FS.loadUpdates).then(() => render(1)); } },
    up: (s) => move(s, -1), down: (s) => move(s, 1), addflathub: () => call("add_remote", { name: "flathub", url: "https://dl.flathub.org/repo/flathub.flatpakrepo" }).then(remotes).then(() => { toast("Flathub is on"); render(1); }).catch(oops),
    setflat: async () => { const s = S.sources.find((s) => s.kind === "system" && s.ready && s.id !== "brew"); if (!s) return toast("Install Flatpak with your system's package manager first"); toast("Your system asks for permission now"); if (await run("install", { source: s.id, id: "flatpak", name: "Flatpak" }, card({ source: s.id, id: "flatpak", name: "Flatpak", type: "package" })) === "done") { S.sources = await call("sources"); await A.addflathub(); toast("Flatpak is ready. Restart your computer once so new apps show up in the menu"); } },
    rmremote: (n) => { const r = S.remotes.find((x) => x.name === n); call("remove_remote", { name: n, user: r?.user }).then(remotes).then(() => { feed(); toast(`${n} was removed`, () => call("add_remote", { name: n, url: r.url }).then(remotes).then(() => render(1)).catch(oops)); render(1); }).catch(oops); }, remotego: () => { const name = $("#rn").value.trim(), url = $("#ru").value.trim(); S.f.rb = 1; render(1); call("add_remote", { name, url }).then(remotes).then(() => { S.sheet = null; S.f.rb = 0; S.res = null; toast(`${name} was added`, Object.assign(() => A.remoteapps(name), { label: "See its apps" })); feed(); render(1); }).catch((e) => { S.f.rb = 0; S.f.rw = String(e); render(1); }); },
    look: async (v) => { if (v) { S.sheet = "addlink"; S.f.al = v; } else S.f.al = $("#al").value; S.look = { busy: 1 }; render(1); try { S.look = { v: await call("link", { url: S.f.al }) }; } catch (e) { S.look = { why: String(e) }; } if (S.sheet === "addlink") render(1); },
    addgo: () => { const v = S.look.v, c = card({ source: "link", id: v.repo, name: v.name, type: "app", version: v.version }); S.sheet = null; go({ v: "app", id: c.key }); if (FS.needBrowser()) return A.browser(c.key); run("install", c.from[0], c); },
    dg: async (v) => { S.f.g = v; S.f.dn = 0; render(1); if (S.f.src) return ofStore(); if (v && !S.droid.groups.find((x) => x.group === v)?.full) { await FS.loadDroid(v); render(1); } }, dmore: () => { S.f.dn = (S.f.dn || 90) + 120; render(1); }, droidclose: () => call("android_close").then(() => toast("Android is closed")).catch(oops),
    droidjob: async (action) => { S.droidWhy = ""; const r = run(action, { source: "fdroid", name: "Android" }); render(1); const x = await r; if (x === "failed") S.droidWhy = S.updFail || ""; S.updFail = null; await FS.loadDroid(); if (FS.phone() && x === "done") { S.lists = {}; S.pick = null; loadFor(cur()); } render(1); return x; }, droidlist: () => A.droidjob("refresh"), droidsetup: async () => { if (await A.droidjob("setup") === "done" && S.droid.ready) A.droidlist(); },
    log: async () => { S.log = null; S.sheet = "log"; render(1); S.log = await call("log").catch((e) => String(e)); if (S.sheet === "log") { render(1); const t = $("#logt"); if (t) t.scrollTop = t.scrollHeight; } }, logclear: () => call("log_clear").then(() => A.log()).catch(oops),
    logcopy: async () => { const t = $("#logt"); try { await navigator.clipboard.writeText(S.log); } catch { t.focus(); t.select(); document.execCommand("copy"); } toast("Log copied"); },
    wc: (v) => { S.f.wc = v; render(1); }, webgo: () => { let u = $("#wu").value.trim(); if (!/^\w+:\/\//.test(u)) u = "https://" + u; let h; try { const x = new URL(u); if (x.protocol !== "https:" || !x.hostname.includes(".")) throw 0; h = x; } catch { S.f.ww = "Type a secure web address, such as https://example.org"; return render(1); } const n = $("#wn").value.trim() || h.hostname.replace(/^www\./, ""), c = card({ source: "web", id: h.href, name: n, type: "web", icon: "web:1062e6", summary: h.hostname }); S.sheet = null; go({ v: "app", id: c.key }); if (!own(c)) A.get(c.key); },
    hub: onGithub, lty: (v) => { S.f.ty = v; render(1); }, stype: (v) => { S.ty = v; draw(); }, sclear: () => { S.ty = ""; S.sf = {}; draw(); }, clearf: () => { S.f = {}; if (cur().v === "addons") S.addl = null; render(1); if (cur().v === "addons") addons(); }, try: (q) => { S.q = q; S.ty = ""; S.sf = {}; S.sheet = null; if (cur().v !== "search") go({ v: "search" }, "search"); render(1); search(); },
    selmode: () => { S.sel = S.sel ? null : []; render(1); }, pick: (k) => { S.sel = S.sel.includes(k) ? S.sel.filter((x) => x !== k) : [...S.sel, k]; render(1); }, selall: () => { S.sel = FS.data(FS.page()).map((c) => c.key); render(1); },
    bulk: async (k) => { const l = S.sel.map((x) => REG[x]).filter(Boolean); S.sel = null; S.sheet = null; render(1); const todo = k === "upd" ? l.filter((c) => updOf(own(c))) : l.filter(own); if (!todo.length) return toast("Those are already current"); toast(`${k === "upd" ? "Updating" : "Removing"} ${todo.length}`); const r = await Promise.all(todo.map((c) => run(k === "upd" ? "update" : "remove", own(c), c))), ok = r.filter((x) => x === "done").length; toast(ok === r.length ? `Done, all ${ok}` : `${ok} done, ${r.length - ok} didn't work`); },
    mkcat: (id) => { const c = S.cats.find((x) => x.id === id); c?.apps.forEach((a) => REG[keyOf(a)] || card(a)); S.f.mk = c ? { id, name: c.name, apps: c.apps.map(keyOf) } : { name: "My favorites", apps: [] }; S.sheet = "mkcat"; render(1); }, mkpick: (k) => { const m = S.f.mk; m.name = $("#mkn").value; m.apps = m.apps.includes(k) ? m.apps.filter((x) => x !== k) : [...m.apps, k]; render(1); },
    mkdone: () => { const m = S.f.mk, apps = m.apps.map((k) => REG[k]).filter(Boolean).map(slim), name = $("#mkn").value.trim() || "My catalog", id = m.id || "c" + Date.now(); if (m.id) { const c = catalogOf(id), old = Object.fromEntries(c.apps.map((a) => [keyOf(a), a])); Object.assign(c, { name, apps: apps.map((a) => old[keyOf(a)] || a) }); } else S.cats.push({ id, name, by: "", apps }); FS.saveCats(); S.sheet = null; S.f = {}; if (cur().id === id) render(1); else go({ v: "catalog", id }); },
    folgo: () => { const url = $("#fcl").value.trim(); call("catalog", { url }).then((v) => addCat(v, url)).catch((e) => { S.f.cw = String(e); render(1); }); }, opencat: () => invoke("open_file").then((text) => text && call("read_catalog", { text }).then((v) => addCat(v, ""))).catch(oops), savecat: (id) => { const c = S.cats.find((x) => x.id === id); saveFile(c.name.replace(/[^\p{L}\p{N}]+/gu, "-").toLowerCase() + ".json", { name: c.name, by: c.by || "", keep: !!c.keep, apps: c.apps }, "Saved. Open it on another computer, or put it on a website to let others follow it"); },
    recat: (id) => { const c = S.cats.find((x) => x.id === id); call("catalog", { url: c.url }).then((v) => { const n = v.apps.length - c.apps.length; Object.assign(c, { name: v.name, by: v.by, apps: v.apps }); FS.saveCats(); toast(n > 0 ? `${n} new app${n === 1 ? "" : "s"}` : "Nothing new"); render(1); }).catch(oops); }, catrm: (id) => { const o = S.cats; S.cats = o.filter((c) => c.id !== id); FS.saveCats(); if (S.stack.length > 1) S.stack.pop(); render(1); toast("Catalog removed", () => { S.cats = o; FS.saveCats(); render(1); }); },
    export: () => saveFile("fluidstore-setup.json", { name: "My setup", by: "", apps: (S.inst || []).filter((p) => !["package", "firmware", "container"].includes(p.type)).map((p) => slim(REG[keyOf(p)] || card(p))), settings: S.set }, "Your setup is saved"),
    import: () => invoke("open_file").then(async (text) => { if (!text) return; const v = await call("read_catalog", { text }); let s = null; try { s = JSON.parse(text).settings; } catch { /* checked above */ } if (s && typeof s === "object") { const n = FS.settle(s); n.themes = themes.clean(n.themes); for (const k of ["theme", "day", "night", "themes", "accent", "density", "ts", "hc", "motion", "every", "auto", "tell", "ask", "foss", "order"]) if (typeof n[k] === typeof S.set[k] && Array.isArray(n[k]) === Array.isArray(S.set[k])) S.set[k] = n[k]; } if (S.first) done(); theme(); FS.save(); addCat(v, ""); }).catch(oops),
    sec: (id) => { S.sec = id; if (!id && S.stack.length > 1 && S.stack[S.stack.length - 2].v === "library") return A.back(); render(id ? 0 : 1); if (id === "github") github(); }, gosec: (id) => { go({ v: "settings" }); A.sec(id); }, theme: pickTheme, accent: (c) => { S.set.accent = c; FS.save(); theme(1); }, tog: (k) => { S.set[k] = !S.set[k]; FS.save(); render(1); }, purge: () => { S.f.purge = !S.f.purge; render(1); },
    icon: async (v) => { S.set.icon = v; FS.save(); render(1); try { await invoke("set_window_icon", { png: v === "default" ? "" : await draws(v) }); } catch (e) { oops(e); } }, url: (u) => invoke("open_url", { url: u }).catch(oops), selfcheck: async () => { await selfCheck(); render(1); }, selfupd: async () => { if (S.selfBusy) return; S.selfBusy = 1; S.selfWhy = ""; render(1); try { await invoke("update_install", { channel: "stable" }); } catch (e) { S.selfWhy = String(e); oops(e); } S.selfBusy = 0; render(1); }, genuine: async () => { S.genuine = (await invoke("self_verify").catch(() => ({}))).status || "unknown"; render(1); },
    diag: async () => { const i = await invoke("install_info").catch(() => ({})); const t = JSON.stringify({ version: S.about.version, os: S.about.os, arch: S.about.arch, install: i.method, window: `${innerWidth}x${innerHeight}`, sources: active(), installed: S.inst?.length, updates: S.upd?.length, catalogs: S.cats.length, problems: S.problems.map((p) => p.name) }, null, 2); try { await navigator.clipboard.writeText(t); toast("Diagnostics copied"); } catch { toast("Couldn't reach the clipboard"); } }, report: () => A.url(`https://github.com/Lin8x/FluidStore/issues/new?template=bug.yml&title=&platform=${S.about.os === "windows" ? "Windows" : "Linux"}`),
    reset: () => { const o = { ...S.set }; Object.assign(S.set, FS.FRESH()); if (o.bg) schedule(); invoke("set_window_icon", { png: "" }).catch(() => {}); theme(1); FS.save(); render(1); toast("Settings reset", () => { Object.assign(S.set, o); if (o.bg) schedule(); theme(1); FS.save(); render(1); }); }, erase: async () => { if ($("#er").value !== "ERASE") return $("#er").focus(); for (const [k, v] of [["settings", {}], ["history", []], ["catalogs", []], ["repos", []], ["publish", []]]) await call("save", { key: k, value: v }); await call("github", { do: "out" }).catch(() => {}); await call("schedule", { on: false, every: 24 }).catch(() => {}); invoke("set_window_icon", { png: "" }).catch(() => {}); location.reload(); },
    wiz: (n) => { S.wiz = +n; render(); }, wizdone: () => { done(); render(); loadFor(cur()); },
  };
  const done = () => { S.first = false; S.set.seen = true; S.set.known = FS.NEWS(); FS.save(); if (!S.upd && !S.checking) S.set.every ? checkAll() : 0; feed(); };
  const slim = (c) => { const p = own(c) || best(c) || c.from[0]; return { source: p.source, id: p.id, name: c.name, summary: c.summary, type: c.type, origin: p.origin || undefined, icon: /^https:/.test(c.icon) ? c.icon : undefined }; };
  function addCat(v, url) { const id = "c" + Date.now(); S.cats.push({ id, name: v.name, by: v.by, apps: v.apps, url, keep: !!v.keep }); FS.saveCats(); S.sheet = null; go({ v: "catalog", id }); }
  const saveFile = (name, v, m) => invoke("save_file", { name, text: JSON.stringify(v, null, 2) }).then((ok) => ok && toast(m)).catch(oops);
  function move(s, d) { const l = active().sort((a, b) => rank(a) - rank(b)), i = l.indexOf(s); if (!l[i + d]) return; [l[i], l[i + d]] = [l[i + d], l[i]]; S.set.order = l; FS.save(); render(1); }
  const draws = (v) => new Promise((ok, no) => { const i = new Image(); i.onload = () => { const c = document.createElement("canvas"); c.width = c.height = 256; c.getContext("2d").drawImage(i, 0, 0, 256, 256); try { ok(c.toDataURL("image/png").split(",")[1]); } catch (e) { no(e); } }; i.onerror = () => no("That icon couldn't be drawn."); i.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(StoreIcons.svg("bag", { variant: v, size: 256 })); });
  Object.assign(FS, { A, go, run, toast, copy, oops });
  /** Android's back button. False means there is nowhere left to go back to. */
  /** What someone opened on a page without leaving it: a category, one store, a search. Back closes that first. */
  const open = ["g", "src", "cat", "ty", "lq"];
  FS.phoneBack = () => { if (S.sheet) { A.close(); return true; } if (S.first) { if (!S.wiz) return false; A.wiz(S.wiz - 1); return true; } if (S.sec && cur().v === "settings") { A.sec(""); return true; } if (S.sel) { S.sel = null; render(1); return true; } if (FS.pubBack?.()) return true; if (open.some((k) => S.f[k])) { for (const k of open) delete S.f[k]; render(1); return true; } if (S.stack.length > 1) { A.back(); return true; } if (cur().v !== "today") { A.tab("today"); return true; } return false; };

  // ---- input ----
  app.addEventListener("click", (e) => { if (e.target.dataset.a === "bg") return A.close(); const b = e.target.closest("[data-a]"); if (!b || b.disabled || b.dataset.a === "bg") return; A[b.dataset.a]?.(b.dataset.v); });
  document.addEventListener("contextmenu", (e) => { const b = e.target.closest?.("[data-ctx]"); if (b) A.sheet("ctx:" + b.dataset.ctx); if (!/INPUT|TEXTAREA/.test(e.target.tagName)) e.preventDefault(); });
  app.addEventListener("input", (e) => {
    const t = e.target, v = t.value;
    if (t.id === "q") { S.q = v; draw(); search(); } else if (t.id === "nq") { S.q = v; if (cur().v !== "search") { S.stack = [{ v: "search" }]; S.tab = "search"; S.f = {}; render(); } else { $("#q", app).value = v; draw(); } search(); }
    else if (t.id === "lq") { S.f.lq = v; clearTimeout(sd); const e = cur().v; sd = setTimeout(() => { if (e === "addons") S.addl = null; render(1); if (e === "addons") addons(); if ((e === "android" || FS.phone() && ["apps", "games"].includes(e)) && v.trim()) droidFind(v.trim()); }, e === "addons" || e === "android" || FS.phone() ? 350 : 90); }
    else if (t.dataset.col || t.dataset.hex) { const k = t.dataset.col || t.dataset.hex, x = editing(), c = v.startsWith("#") ? v : "#" + v; if (!x || !themes.okHex(c)) return; x.c[k] = c.toLowerCase(); const o = app.querySelector(t.dataset.col ? `[data-hex="${k}"]` : `[data-col="${k}"]`); if (o) o.value = x.c[k]; themes.paint(); FS.save(); }
    else if (t.dataset.accent) { S.set.accent = v; themes.paint(); FS.save(); } else if (t.id === "tname") { const x = editing(); if (x) { x.n = v.trim().slice(0, 40) || "My theme"; FS.save(); } } else if (t.id === "pq") $("#pl", app).innerHTML = FS.pal(v); else if (t.id === "setq") { S.f.setq = v; $("#setl", app).innerHTML = FS.setList(); }
  });
  app.addEventListener("change", (e) => { const t = e.target, d = t.dataset; if (d.every) { if (t.value === "own") { S.sheet = "every"; return render(1); } S.set.every = +t.value; if (!S.set.every && S.set.bg) S.set.bg = false; FS.save(); schedule(); render(1); } else if (d.col || d.hex || d.accent || t.id === "tname") render(1); else if (d.set) { S.set[d.set] = d.set === "ts" ? +t.value : t.value; FS.save(); render(1); } else if (d.sel) { const v = cur().v; S.f[d.sel] = t.value; if (v === "apps" && d.sel === "cat") return A.fcat(t.value); if ((v === "android" || (v === "apps" && FS.phone())) && ["g", "src"].includes(d.sel)) { S.f.dn = 0; if (S.f.src) { render(1); return ofStore(); } return A.dg(S.f.g || ""); } if (v === "addons" && d.sel !== "st") S.addl = null; render(1); if (v === "addons" && d.sel !== "st") addons(); } else if (d.sf) { S.sf[d.sf] = t.value; draw(); } });
  addEventListener("keydown", (e) => {
    const m = e.ctrlKey || e.metaKey, k = e.key.toLowerCase(), field = /INPUT|TEXTAREA|SELECT/.test(e.target.tagName);
    if (m && k === "k") { e.preventDefault(); A.sheet("pal"); } else if (m && k === ",") { e.preventDefault(); A.go("settings"); } else if (m && k === "f") { const n = ["lq", "setq", "q", "nq"].map((i) => document.getElementById(i)).find((n) => n?.offsetParent); if (n) { e.preventDefault(); n.focus(); n.select(); } } else if (m && k === "z" && undoFn && !field) A.undo(); else if (m && ["r", "p"].includes(k) || k === "f5") e.preventDefault();
    else if (e.key === "Escape" && S.sheet) A.close(); else if (e.key === "Escape" && !field) A.back(); else if (e.altKey && e.key === "ArrowLeft") A.back();
    else if (e.key === "Enter" && ["q", "nq"].includes(e.target.id)) { const w = FS.asked(S.q.trim()); if (w) { e.preventDefault(); onGithub(w.user + "|" + w.q); } }
    else if (e.key === "Enter" && S.sheet && e.target.tagName === "INPUT") { const b = S.sheet === "pal" ? $("#pl button", app) : S.sheet === "addlink" ? $('.sheet [data-a="look"]', app) : $(".sheet .btn.pri:not([disabled]),.sheet .btn.dan", app); if (b) { e.preventDefault(); b.click(); } }
    else if (e.key === "Tab" && S.sheet) { const l = [...app.querySelectorAll(".sheet button,.sheet input,.sheet select")].filter((n) => !n.disabled), i = l.indexOf(document.activeElement); if (e.shiftKey ? i <= 0 : i === l.length - 1) { e.preventDefault(); l[e.shiftKey ? l.length - 1 : 0]?.focus(); } }
    else if (e.key.startsWith("Arrow") && !field && !m && !e.altKey) { // Arrow keys and remotes: go to the nearest control that way
      const c = document.activeElement, from = c && app.contains(c) && c !== app ? c.getBoundingClientRect() : null, l = [...app.querySelectorAll(S.sheet ? ".sheet button,.sheet select,.sheet input" : "button,select,input")].filter((n) => n !== c && n.offsetParent && !n.disabled); if (!from) return;
      const ux = { ArrowLeft: -1, ArrowRight: 1 }[e.key] || 0, uy = { ArrowUp: -1, ArrowDown: 1 }[e.key] || 0, cx = from.x + from.width / 2, cy = from.y + from.height / 2; let hit, bd = 1e9; l.forEach((n) => { const r = n.getBoundingClientRect(), dx = r.x + r.width / 2 - cx, dy = r.y + r.height / 2 - cy, al = dx * ux + dy * uy, ac = Math.abs(dx * uy) + Math.abs(dy * ux); if (al > 4 && al + ac * 2.2 < bd) { bd = al + ac * 2.2; hit = n; } }); if (hit) { e.preventDefault(); hit.focus(); hit.scrollIntoView({ block: "nearest" }); }
    }
  });
  // Apps come and go while FluidStore isn't in front.
  let seen = 0; document.addEventListener("visibilitychange", () => { if (document.hidden || !FS.phone() || !S.inst || S.first || Object.keys(S.jobs).length || Date.now() - seen < 4e3) return; seen = Date.now(); Promise.all([FS.loadInstalled(), S.upd && FS.loadUpdates()]).then(() => !S.sheet && render(1)); });
  addEventListener("offline", () => { S.online = false; render(1); }); addEventListener("online", () => { if (!S.online) reload(); });

  // ---- start ----
  (async () => {
    themes.paint(); const [d, a, s] = await Promise.all([call("load").catch(() => ({})), call("about").catch(() => S.about), call("sources").catch(() => [])]);
    Object.assign(S.set, FS.settle(d.settings || {})); S.set.themes = themes.clean(S.set.themes); S.history = d.history || []; S.cats = d.catalogs || []; S.pubs = d.publish || []; S.about = a; S.sources = s; S.first = !S.set.seen;
    // Someone who used an older version already has these on. Only what is new since then is asked about.
    if (S.set.seen && !S.set.known) { S.set.known = FS.NEWS().filter((x) => !["kde", "gnome"].includes(x)); FS.save(); }
    themes.paint(); render(); app.focus(); if (S.set.bg) schedule();
    if (S.set.news && S.set.news !== a.version && !S.first) call("details", { source: "link", id: "Lin8x/FluidStore" }).then((v) => { if (v.version === a.version && v.releases[0].text) { S.news = v.releases[0].text.replace(/^#+ /gm, "").replace(/\*\*/g, ""); S.sheet = "news"; render(1); } }).catch(() => {}); if (S.set.news !== a.version) { S.set.news = a.version; FS.save(); }
    await Promise.all([loadFor(cur()), FS.loadDroid(), FS.loadFluid(false).then(FS.loadInstalled).then(() => render(1)), remotes()]); render(1); carryOn();
    if (S.droid?.ready) call("warm").catch(() => {});
    ft = Date.now(); if (S.first || !S.set.every) { await FS.loadFluid(true); return render(1); }
    if (due()) return checkAll(); S.checking = true; await Promise.all([FS.loadFluid(true), FS.loadUpdates()]); S.checking = false; if (!S.sheet) render(1);
  })();
})();
