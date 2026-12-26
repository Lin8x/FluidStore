// FluidStore's window, part 3: what buttons do, changes and their progress, and starting up.
"use strict";
(() => {
  const { T, $, app, root, invoke, call, esc, S, REG, keyOf, card, src, enabled, active, rank, own, best, updOf, render } = FS;
  const cur = () => S.stack[S.stack.length - 1], word = { setup: "Setting up", install: "Getting", update: "Updating", remove: "Removing", "update-all": "Updating", refresh: "Refreshing" };

  // ---- messages ----
  let tt, undoFn = null;
  FS.showToast = () => { const n = $(".toast", app); if (!n || !S.toast) return; n.hidden = false; n.innerHTML = `<span>${esc(S.toast)}</span>${undoFn ? `<button data-a="undo">${undoFn.label || "Undo"}</button>` : ""}`; };
  function toast(m, undo) { undoFn = undo || null; S.toast = m; FS.showToast(); clearTimeout(tt); tt = setTimeout(() => { S.toast = null; undoFn = null; const n = $(".toast", app); if (n) n.hidden = true; }, 6500); }
  const oops = (e) => { call("log_add", { text: String(e) }).catch(() => {}); toast(String(e), Object.assign(() => A.log(), { label: "Log" })); };
  addEventListener("error", (e) => e.message && call("log_add", { text: `${e.message} ${(e.filename || "").split("/").pop()}:${e.lineno}` }).catch(() => {}));
  addEventListener("unhandledrejection", (e) => call("log_add", { text: String(e.reason?.stack || e.reason) }).catch(() => {}));

  // ---- changes ----
  let count = 0; const waiting = {};
  /** Starts one change and resolves when it is over: "done", "stopped" or "failed". */
  function run(action, p, c, more = {}) {
    if (c && FS.jobOf(c)) return Promise.resolve("busy");
    const job = `j${++count}`, name = c?.name || p.name || src(p.source).name; if (c) delete S.fail[c.key];
    S.jobs[job] = { job, source: p.source, id: p.id, name, word: word[action], action, percent: null, step: "", all: action === "update-all" };
    const icon = p.source === "fluid" ? fluidIcon(p.id) : Promise.resolve(p.source === "web" ? letterIcon(c || p, p) : "");
    icon.then((i) => invoke("job", { args: { job, source: p.source, action, id: p.id || "", origin: p.origin || "", name, icon: i, ...more } })).catch((e) => over({ job, state: "failed", why: String(e) }));
    if (c) paint(c); if (S.jobs[job]?.all || cur().v === "activity") render(1);
    return new Promise((ok) => (waiting[job] = ok));
  }
  /** For a site that offers no icon of its own. */
  const letterIcon = (c, p) => { const k = /^web:[0-9a-f]{6}$/.test(p.icon || "") ? "#" + p.icon.slice(4) : "#1062e6"; return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><rect x="4" y="4" width="120" height="120" rx="28" fill="${k}"/><text x="64" y="88" font-family="sans-serif" font-size="68" font-weight="700" text-anchor="middle" fill="#fff">${esc([...c.name][0].toUpperCase())}</text></svg>`; };
  /** The launcher entry of a new Fluid app gets the app's own icon. */
  const fluidIcon = (id) => id === "fluidmessages" ? fetch(`fluid/${id}.png`).then((r) => r.blob()).then((b) => new Promise((ok) => { const f = new FileReader(); f.onload = () => ok(`<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 256 256"><image width="256" height="256" xlink:href="${f.result}"/></svg>`); f.readAsDataURL(b); })).catch(() => "") : fetch(`fluid/${id}.svg`).then((r) => r.text()).then((t) => t.slice(Math.max(0, t.indexOf("<svg")))).catch(() => "");
  function paint(c) { app.querySelectorAll("[data-get]").forEach((n) => { if (n.dataset.get !== c.key) return; const b = n.querySelector(".get"), v = n.querySelector(".ring .v"), j = FS.jobOf(c); if (!b) return; if (j && v && j.percent != null) { v.setAttribute("stroke-dashoffset", 88 - j.percent * .88); v.parentNode.classList.remove("wait"); return; } if (j && v) return; const t = document.createElement("div"), had = document.activeElement === b; t.innerHTML = FS.get(c, n.dataset.pri); b.replaceWith(t.firstChild); if (had) n.querySelector(".get")?.focus({ preventScroll: true }); }); }
  function over(e) {
    const j = S.jobs[e.job]; if (!j) return; delete S.jobs[e.job]; const c = Object.values(REG).find((c) => c.from.some((p) => p.source === j.source && p.id === j.id));
    if (e.state === "failed") { if (c && !j.all) S.fail[c.key] = e.why; if (j.all || !c) S.updFail = [`${src(j.source).name} couldn't finish`, e.why]; toast(`${j.name}: ${e.why}`, Object.assign(() => A.log(), { label: "Log" })); }
    if (e.state === "stopped") toast("Stopped");
    if (e.state === "done" && c) settle(j, c, e.result);
    waiting[e.job]?.(e.state); delete waiting[e.job]; later(); render(1);
  }
  /** Shows the result right away. The full look through every source follows a moment later. */
  function settle(j, c, r) {
    const p = c.from.find((p) => p.source === j.source && p.id === j.id), k = keyOf(p), u = updOf(p);
    if (j.action === "install") FS.setInstalled([...(S.inst || []).filter((x) => keyOf(x) !== k), { ...p, name: c.name, type: c.type, icon: p.icon || c.icon, version: r?.version || p.version || "", opens: ["fluid", "link", "web", "fdroid"].includes(p.source) || (S.about.os === "windows" && c.type !== "cli") || p.source === "flatpak" }]);
    if (j.action === "remove") FS.setInstalled((S.inst || []).filter((x) => keyOf(x) !== k));
    if (u) { S.upd = S.upd.filter((x) => keyOf(x) !== k); if (j.action === "update" && S.instMap[k]) S.instMap[k].version = r?.version || u.new_version; }
    if (p.source === "fluid" && S.fluid) { const f = S.fluid.find((x) => x.app.id === p.id); if (f) { f.installed = j.action !== "remove"; f.update = false; if (f.installed) f.app.version = r?.version || f.app.new_version; else f.app.version = ""; } }
  }
  let lt; const later = () => { clearTimeout(lt); lt = setTimeout(async () => { if (Object.keys(S.jobs).length) return later(); await FS.loadFluid(false).then(() => refluid()); await Promise.all([FS.loadInstalled(), FS.loadUpdates(), loadKept(), about()]); if (S.sheet) return; render(1); }, 1200); };
  const about = async () => { S.about = await call("about").catch(() => S.about); };
  const loadKept = async () => { const d = await call("load").catch(() => null); if (d) S.history = d.history; };
  let ft = 0; const refluid = async () => { if (Date.now() - ft > 6e4) { ft = Date.now(); await FS.loadFluid(true); } };
  T.event.listen("job", ({ payload: e }) => {
    const j = S.jobs[e.job]; if (!j) return; if (e.state !== "running") return over(e);
    j.percent = e.percent ?? j.percent; j.step = e.step; const c = Object.values(REG).find((c) => c.from.some((p) => p.source === j.source && p.id === j.id)); if (c) paint(c);
    app.querySelectorAll(`[data-step="${j.job}"]`).forEach((n) => (n.textContent = e.step || "Working")); app.querySelectorAll(`[data-bar="${j.job}"] i`).forEach((n) => (n.style.width = (j.percent ?? 4) + "%")); app.querySelectorAll(`[data-pct="${j.job}"]`).forEach((n) => (n.textContent = j.percent + "%"));
  });

  // ---- moving around ----
  const need = { today: ["popular", "trending", "recently-added", "game", "office"], apps: ["popular", "recently-updated"], games: ["game"] };
  async function loadFor(e) {
    if (e.v === "android") { const had = S.droid; await FS.loadDroid(); if (cur().v === "android") render(1); if (S.droid?.ready && !S.droid.apps && !had?.asked) { S.droid.asked = 1; A.droidlist(); } }
    if (e.v === "web" && !S.lists.web) { S.lists.web = { l: (await call("web").catch(() => [])).map((p) => Object.assign(card(p), { cat: p.cat })), page: 1, end: true }; if (cur().v === "web") render(1); }
    const names = need[e.v] || (e.v === "list" ? [e.id] : []);
    if (e.v === "today" && !S.pick) { const d = new Date(), day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; call("pick", { day }).then((v) => { if (v.id) { S.pick = card({ ...v, from: [{ source: v.source, id: v.id, origin: v.origin, name: v.name, summary: v.summary, type: v.type, icon: v.icon }] }); S.page[S.pick.key] = { v }; if (cur().v === "today") render(1); } }).catch(() => {}); }
    const todo = names.filter((n) => !S.lists[n]?.page && !S.lists[n]?.busy); await Promise.all(todo.map((n) => FS.list(n)));
    if (todo.length && cur().v === e.v && !S.sheet) render(1);
    if (e.v === "app") loadApp(REG[e.id]); if (e.v === "manage" && S.f.mtab === "perm") loadPerms(e.id); if (e.v === "source" && e.id === "flatpak") remotes().then(() => render(1));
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
    if (["app", "game"].includes(c.type) && !c.searched && !["link", "web", "fdroid"].includes(p.source)) { S.copies = c.key; if (cur().id === c.key) render(1); await copies(c); S.copies = ""; if (cur().id === c.key && !S.sheet) render(1); }
  }
  async function loadPerms(k) { const id = S.instMap[k]?.id; S.perms = { id: "" }; try { S.perms = { id, l: await call("perms", { id }) }; } catch (e) { S.perms = { id, why: String(e) }; } render(1); }
  const remotes = async () => { if (src("flatpak").ready) S.remotes = await call("remotes").catch(() => S.remotes || []); };
  const go = (e, tab) => { if (tab) { S.stack = [e]; S.tab = tab; } else if (JSON.stringify([cur().v, cur().id]) !== JSON.stringify([e.v, e.id])) S.stack.push(e); S.sheet = null; S.sel = null; S.f = {}; render(); loadFor(e); };

  let sn = 0, sd;
  function search() {
    clearTimeout(sd); const q = S.q.trim(); if (!q || q.length < 2 || /github\.com\/|^[\w-]+\/[\w.-]+$/.test(q)) return; if (S.res?.q === q) return;
    sd = setTimeout(async () => { const n = ++sn, r = await call("search", { q, only: active() }).catch((e) => ({ results: [], problems: [{ name: "Search", why: String(e) }] })); if (n !== sn) return; S.res = { q, l: r.results.map(card), problems: r.problems }; draw(); }, 280);
  }
  const draw = () => { const n = $("#sres", app); if (n) { n.innerHTML = FS.V.results(); FS.lazy(); } };
  const theme = () => { const t = S.set.theme === "system" ? (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light") : S.set.theme; root.classList.toggle("dark", t !== "light"); root.classList.toggle("black", t === "black"); const c = { purple: ["#6a3fe0", "#b79dff"], green: ["#117a3d", "#6fdc98"], orange: ["#b34a00", "#ffa861"], pink: ["#c02569", "#ff94bd"] }[S.set.accent]; c ? root.style.setProperty("--acc", c[t === "light" ? 0 : 1]) : root.style.removeProperty("--acc"); };
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", theme);
  async function reload() { S.lists = {}; S.pick = null; S.online = true; render(1); await loadFor(cur()); }
  async function checkAll() { S.upd = null; render(1); ft = 0; await refluid(); await FS.loadInstalled(); await FS.loadUpdates(); if (S.droid?.apps) await run("refresh", { source: "fdroid", name: "Android apps" }).then(() => FS.loadUpdates()); S.set.checked = Date.now() / 1000; FS.save(); render(1); }
  async function selfCheck() { S.self = await invoke("update_check", { channel: "stable" }).catch((e) => ({ error: String(e) })); }
  const list = (v) => v.split("|").map((k) => REG[k]).filter(Boolean);

  const A = {
    tab: (v) => { go({ v }, v); if (v === "search") $("#q", app)?.focus(); }, root: (v) => { S.sec = ""; go({ v }, v); }, go: (v) => { if (v === "settings") S.sec = ""; go({ v }); }, swap: (v) => { S.stack[S.stack.length - 1] = { v }; if (S.stack.length === 1) S.tab = v; S.f = {}; render(); },
    back: () => { if (S.stack.length < 2) return; S.stack.pop(); cur().back = 1; S.sheet = null; S.sel = null; S.f = {}; render(); }, app: (id) => go({ v: "app", id }), manage: (id) => go({ v: "manage", id }), source: (id) => go({ v: "source", id }), catalog: (id) => go({ v: "catalog", id }),
    list: (id) => go({ v: "list", id, t: FS.CATS.find((c) => c[0] === id)?.[1] || { popular: "Popular", trending: "Catching on", "recently-added": "New arrivals", "recently-updated": "Recently updated", game: "Games" }[id] }), instsrc: (id) => { go({ v: "installed" }); S.f.src = id; render(1); },
    get: async (k) => {
      const c = REG[k], p = best(c); if (!p) return;
      // Several ways to install it: the person chooses. Only one: it starts right away.
      if (S.set.ask && ["app", "game", "package"].includes(c.type) && !["fluid", "link", "web", "fdroid"].includes(p.source)) {
        if (!c.searched) { S.finding = k; paint(c); await copies(c); if (S.finding !== k) return; S.finding = ""; paint(c); }
        if (c.from.filter((q) => enabled(q.source)).length > 1) { S.sheet = "src:" + k; return render(1); }
      }
      run("install", best(c), c);
    }, nofind: () => { const c = REG[S.finding]; S.finding = ""; if (c) paint(c); }, update: (k) => { const p = S.instMap[k], c = Object.values(REG).find((c) => c.from.some((x) => keyOf(x) === k)) || (p && card(p)); S.sheet = null; if (p && c) { if (S.drawn) render(1); run("update", p, c); } },
    open: (k) => { const p = S.instMap[k]; if (!p) return; if (S.sheet) { S.sheet = null; render(1); } if (!p.opens) return A.manage(k); toast(`Opening ${p.name}`); call("open", { source: p.source, id: p.id, name: p.name }).catch(oops); },
    stop: (j) => call("stop", { job: j }), choose: (v) => { const [k, to] = v.split("|"), c = REG[k], o = own(c), p = c.from.find((x) => keyOf(x) === to); if (o && keyOf(o) === to) return A.close(); if (o) { S.sheet = `swap:${v}`; return render(1); } S.sheet = null; render(1); run("install", p, c); },
    swapgo: async (v) => { const [k, to] = v.split("|"), c = REG[k], o = own(c), p = c.from.find((x) => keyOf(x) === to); S.sheet = null; render(1); if (await run("install", p, c) === "done" && await run("remove", o, c) === "done") toast(`${c.name} now comes from ${src(p.source).name}`); },
    remove: (k) => { const p = S.instMap[k], c = REG[k] || card(p), purge = !!S.f.purge; S.sheet = null; S.f.purge = 0; if (cur().v === "manage") S.stack.pop(); render(1); run("remove", p, c, { purge }).then((r) => r === "done" && toast(`${p.name} was removed`, purge ? null : () => run("install", p, c))); },
    updall: () => { S.sheet = null; S.updFail = null; const by = {}; (S.upd || []).forEach((p) => (by[p.source] ||= []).push(p)); if (!S.upd?.length) return toast("Everything is current"); if (cur().v !== "updates") go({ v: "updates" }); for (const s in by) { if (src(s).can.includes("updates") && by[s].length > 1) run("update-all", { source: s, name: src(s).name }); else by[s].forEach((p) => run("update", S.instMap[keyOf(p)] || p, REG[keyOf(p)] || card(p))); } render(1); },
    updsrc: (s) => { S.updFail = null; run("update-all", { source: s, name: src(s).name }); render(1); }, updsome: (v) => list(v).forEach((c) => { const p = own(c); if (p && updOf(p)) run("update", p, c); }), getall: (v) => { const l = list(v); l.forEach((c) => { const p = best(c); if (p && !own(c)) run("install", p, c); }); toast(`Getting ${l.length} app${l.length === 1 ? "" : "s"}`); },
    refresh: (s) => run("refresh", { source: s, name: src(s).name + "'s list" }).then((r) => { if (r === "done") { toast(`${src(s).name}'s list is fresh`); checkAll(); } }), check: checkAll, nofail: () => { S.updFail = null; render(1); }, unfail: (k) => { delete S.fail[k]; render(1); }, reload, refluid: () => { ft = 0; refluid().then(() => render(1)); }, more: (i) => { S.f["x" + i] = 1; render(1); }, unfold: (k) => { S.f[k] = !S.f[k]; render(1); },
    hold: (k) => { const p = S.instMap[k], on = !p.held; call("hold", { source: p.source, id: p.id, on }).then(() => { p.held = on; toast(on ? `${p.name} stays on this version` : `${p.name} gets updates again`); if (on) S.upd = S.upd?.filter((x) => keyOf(x) !== k); else FS.loadUpdates().then(() => render(1)); render(1); }).catch(oops); },
    mtab: (t) => { S.f.mtab = t; render(1); if (t === "perm") loadPerms(cur().id); }, perms: (k) => { if (!k) return; go({ v: "manage", id: k }); A.mtab("perm"); }, perm: (key) => { const x = S.perms.l.find((p) => p.key === key), on = !x.on; x.on = on; render(1); call("set_perm", { id: S.perms.id, key, on }).catch((e) => { x.on = !on; oops(e); render(1); }); }, permreset: () => call("reset_perms", { id: S.perms.id }).then(() => { toast("Back to the app's defaults"); loadPerms(cur().id); }).catch(oops),
    sheet: (k) => { S.sheet = k; if (k !== "addlink") S.look = null; render(1); }, close: () => { S.sheet = null; render(1); }, undo: () => { const f = undoFn; undoFn = null; S.toast = null; const n = $(".toast", app); if (n) n.hidden = true; f?.(); }, undoh: (i) => { const h = S.history[i], c = REG[h.source + ":" + h.id] || card({ source: h.source, id: h.id, name: h.name, type: "app" }); if (h.what === "Installed") { const p = S.instMap[h.source + ":" + h.id]; if (!p) return toast(`${h.name} isn't installed any more`); S.sheet = "rm:" + keyOf(p); return render(1); } run("install", c.from[0], c); render(1); },
    srctog: (id) => { const o = S.set.off, on = o.includes(id); S.set.off = on ? o.filter((x) => x !== id) : [...o, id]; S.res = null; FS.save(); render(1); if (!S.first) { toast(`${src(id).name} is ${on ? "on" : "off. Apps you got from it stay"}`); FS.loadInstalled().then(FS.loadUpdates).then(() => render(1)); } },
    up: (s) => move(s, -1), down: (s) => move(s, 1), noflat: () => { S.set.noflat = 1; FS.save(); render(1); }, addflathub: () => call("add_remote", { name: "flathub", url: "https://dl.flathub.org/repo/flathub.flatpakrepo" }).then(remotes).then(() => { toast("Flathub is on"); render(1); }).catch(oops),
    setflat: async () => { const s = S.sources.find((s) => s.kind === "system" && s.ready && s.id !== "brew"); if (!s) return toast("Install Flatpak with your system's package manager first"); toast("Your system asks for permission now"); if (await run("install", { source: s.id, id: "flatpak", name: "Flatpak" }, card({ source: s.id, id: "flatpak", name: "Flatpak", type: "package" })) === "done") { S.sources = await call("sources"); await A.addflathub(); toast("Flatpak is ready. Restart your computer once so new apps show up in the menu"); } },
    rmremote: (n) => { const r = S.remotes.find((x) => x.name === n); call("remove_remote", { name: n, user: r?.user }).then(remotes).then(() => { toast(`${n} was removed`, () => call("add_remote", { name: n, url: r.url }).then(remotes).then(() => render(1)).catch(oops)); render(1); }).catch(oops); }, remotego: () => { const name = $("#rn").value.trim(), url = $("#ru").value.trim(); call("add_remote", { name, url }).then(remotes).then(() => { S.sheet = null; toast(`${name} was added`); render(1); }).catch((e) => { S.f.rw = String(e); render(1); }); },
    look: async (v) => { if (v) { S.sheet = "addlink"; S.f.al = v; } else S.f.al = $("#al").value; S.look = { busy: 1 }; render(1); try { S.look = { v: await call("link", { url: S.f.al }) }; } catch (e) { S.look = { why: String(e) }; } if (S.sheet === "addlink") render(1); },
    addgo: () => { const v = S.look.v, c = card({ source: "link", id: v.repo, name: v.name, type: "app", version: v.version }); S.sheet = null; go({ v: "app", id: c.key }); run("install", c.from[0], c); },
    dg: async (v) => { S.f.dg = v; S.f.dn = 0; render(1); $(".main", app).scrollTop = 0; if (v && !S.droid.groups.find((x) => x.group === v)?.full) { await FS.loadDroid(v); render(1); } }, dmore: () => { S.f.dn = (S.f.dn || 90) + 120; render(1); }, droidclose: () => call("android_close").then(() => toast("Android is closed")).catch(oops),
    droidjob: async (action) => { S.droidWhy = ""; const r = run(action, { source: "fdroid", name: "Android" }); render(1); const x = await r; if (x === "failed") S.droidWhy = S.updFail?.[1] || ""; S.updFail = null; await FS.loadDroid(); render(1); return x; }, droidlist: () => A.droidjob("refresh"), droidsetup: async () => { if (await A.droidjob("setup") === "done" && S.droid.ready) A.droidlist(); },
    log: async () => { S.log = null; S.sheet = "log"; render(1); S.log = await call("log").catch((e) => String(e)); if (S.sheet === "log") { render(1); const t = $("#logt"); if (t) t.scrollTop = t.scrollHeight; } }, logclear: () => call("log_clear").then(() => A.log()).catch(oops),
    logcopy: async () => { const t = $("#logt"); try { await navigator.clipboard.writeText(S.log); } catch { t.focus(); t.select(); document.execCommand("copy"); } toast("Log copied"); },
    wc: (v) => { S.f.wc = v; render(1); }, webgo: () => { let u = $("#wu").value.trim(); if (!/^\w+:\/\//.test(u)) u = "https://" + u; let h; try { const x = new URL(u); if (x.protocol !== "https:" || !x.hostname.includes(".")) throw 0; h = x; } catch { S.f.ww = "Type a secure web address, such as https://example.org"; return render(1); } if (!S.about.browser) { S.f.ww = "This needs Chrome, Chromium, Edge, Brave or Vivaldi on this computer."; return render(1); } const n = $("#wn").value.trim() || h.hostname.replace(/^www\./, ""), c = card({ source: "web", id: h.href, name: n, type: "web", icon: "web:1062e6", summary: h.hostname }); S.sheet = null; go({ v: "app", id: c.key }); run("install", c.from[0], c); },
    lty: (v) => { S.f.ty = v; render(1); }, stype: (v) => { S.ty = v; draw(); }, sclear: () => { S.ty = ""; S.sf = {}; draw(); }, clearf: () => { S.f = {}; render(1); }, try: (q) => { S.q = q; S.ty = ""; S.sf = {}; S.sheet = null; if (cur().v !== "search") go({ v: "search" }, "search"); render(1); search(); },
    selmode: () => { S.sel = S.sel ? null : []; render(1); }, pick: (k) => { S.sel = S.sel.includes(k) ? S.sel.filter((x) => x !== k) : [...S.sel, k]; render(1); }, selall: () => { S.sel = FS.data(FS.page()).map((c) => c.key); render(1); },
    bulk: async (k) => { const l = S.sel.map((x) => REG[x]).filter(Boolean); S.sel = null; S.sheet = null; render(1); const todo = k === "upd" ? l.filter((c) => updOf(own(c))) : l.filter(own); if (!todo.length) return toast("Those are already current"); toast(`${k === "upd" ? "Updating" : "Removing"} ${todo.length}`); const r = await Promise.all(todo.map((c) => run(k === "upd" ? "update" : "remove", own(c), c))), ok = r.filter((x) => x === "done").length; toast(ok === r.length ? `Done, all ${ok}` : `${ok} done, ${r.length - ok} didn't work`); },
    mkcat: (id) => { const c = S.cats.find((x) => x.id === id); c?.apps.forEach((a) => REG[keyOf(a)] || card(a)); S.f.mk = c ? { id, name: c.name, apps: c.apps.map(keyOf) } : { name: "My favorites", apps: [] }; S.sheet = "mkcat"; render(1); }, mkpick: (k) => { const m = S.f.mk; m.name = $("#mkn").value; m.apps = m.apps.includes(k) ? m.apps.filter((x) => x !== k) : [...m.apps, k]; render(1); },
    mkdone: () => { const m = S.f.mk, apps = m.apps.map((k) => REG[k]).filter(Boolean).map(slim), name = $("#mkn").value.trim() || "My catalog", id = m.id || "c" + Date.now(); if (m.id) Object.assign(S.cats.find((c) => c.id === id), { name, apps }); else S.cats.push({ id, name, by: "", apps }); FS.saveCats(); S.sheet = null; S.f = {}; if (cur().id === id) render(1); else go({ v: "catalog", id }); },
    folgo: () => { const url = $("#fcl").value.trim(); call("catalog", { url }).then((v) => addCat(v, url)).catch((e) => { S.f.cw = String(e); render(1); }); }, opencat: () => invoke("open_file").then((text) => text && call("read_catalog", { text }).then((v) => addCat(v, ""))).catch(oops), savecat: (id) => { const c = S.cats.find((x) => x.id === id); saveFile(c.name.replace(/[^\p{L}\p{N}]+/gu, "-").toLowerCase() + ".json", { name: c.name, by: c.by || "", apps: c.apps }, "Saved. Put it on a website to let others follow it"); },
    recat: (id) => { const c = S.cats.find((x) => x.id === id); call("catalog", { url: c.url }).then((v) => { const n = v.apps.length - c.apps.length; Object.assign(c, { name: v.name, by: v.by, apps: v.apps }); FS.saveCats(); toast(n > 0 ? `${n} new app${n === 1 ? "" : "s"}` : "Nothing new"); render(1); }).catch(oops); }, catrm: (id) => { const o = S.cats; S.cats = o.filter((c) => c.id !== id); FS.saveCats(); if (S.stack.length > 1) S.stack.pop(); render(1); toast("Catalog removed", () => { S.cats = o; FS.saveCats(); render(1); }); },
    export: () => saveFile("fluidstore-setup.json", { name: "My setup", by: "", apps: (S.inst || []).filter((p) => !["package", "firmware", "container"].includes(p.type)).map((p) => slim(REG[keyOf(p)] || card(p))), settings: S.set }, "Your setup is saved"),
    import: () => invoke("open_file").then(async (text) => { if (!text) return; const v = await call("read_catalog", { text }); let s = null; try { s = JSON.parse(text).settings; } catch { /* checked above */ } if (s && typeof s === "object") for (const k of ["theme", "accent", "density", "ts", "hc", "motion", "daily", "ask", "foss", "order"]) if (typeof s[k] === typeof S.set[k]) S.set[k] = s[k]; if (S.first) done(); theme(); FS.save(); addCat(v, ""); }).catch(oops),
    sec: (id) => { S.sec = id; render(1); }, gosec: (id) => { go({ v: "settings" }); S.sec = id; render(1); }, theme: (t) => { S.set.theme = t; theme(); FS.save(); render(1); }, accent: (c) => { S.set.accent = c; theme(); FS.save(); render(1); }, tog: (k) => { S.set[k] = !S.set[k]; FS.save(); render(1); }, purge: () => { S.f.purge = !S.f.purge; render(1); },
    icon: async (v) => { S.set.icon = v; FS.save(); render(1); try { await invoke("set_window_icon", { png: v === "default" ? "" : await draws(v) }); } catch (e) { oops(e); } }, url: (u) => invoke("open_url", { url: u }).catch(oops), selfcheck: async () => { await selfCheck(); render(1); }, selfupd: async () => { if (S.selfBusy) return; S.selfBusy = 1; S.selfWhy = ""; render(1); try { await invoke("update_install", { channel: "stable" }); } catch (e) { S.selfWhy = String(e); oops(e); } S.selfBusy = 0; render(1); }, genuine: async () => { S.genuine = (await invoke("self_verify").catch(() => ({}))).status || "unknown"; render(1); },
    diag: async () => { const i = await invoke("install_info").catch(() => ({})); const t = JSON.stringify({ version: S.about.version, os: S.about.os, arch: S.about.arch, install: i.method, window: `${innerWidth}x${innerHeight}`, sources: active(), installed: S.inst?.length, updates: S.upd?.length, catalogs: S.cats.length, problems: S.problems.map((p) => p.name) }, null, 2); try { await navigator.clipboard.writeText(t); toast("Diagnostics copied"); } catch { toast("Couldn't reach the clipboard"); } }, report: () => A.url(`https://github.com/Lin8x/FluidStore/issues/new?template=bug.yml&title=&platform=${S.about.os === "windows" ? "Windows" : "Linux"}`),
    reset: () => { const o = { ...S.set }; Object.assign(S.set, { theme: "system", accent: "blue", density: "Comfortable", ts: 1, hc: false, motion: "Standard", daily: true, ask: true, foss: false, off: [], order: [], icon: "default" }); invoke("set_window_icon", { png: "" }).catch(() => {}); theme(); FS.save(); render(1); toast("Settings reset", () => { Object.assign(S.set, o); theme(); FS.save(); render(1); }); }, erase: async () => { if ($("#er").value !== "ERASE") return $("#er").focus(); for (const [k, v] of [["settings", {}], ["history", []], ["catalogs", []]]) await call("save", { key: k, value: v }); invoke("set_window_icon", { png: "" }).catch(() => {}); location.reload(); },
    wiz: (n) => { S.wiz = +n; render(); }, wizdone: () => { done(); render(); loadFor(cur()); },
  };
  const done = () => { S.first = false; S.set.seen = true; FS.save(); };
  const slim = (c) => { const p = own(c) || best(c) || c.from[0]; return { source: p.source, id: p.id, name: c.name, summary: c.summary, type: c.type, origin: p.origin || undefined, icon: /^https:/.test(c.icon) ? c.icon : undefined }; };
  function addCat(v, url) { const id = "c" + Date.now(); S.cats.push({ id, name: v.name, by: v.by, apps: v.apps, url }); FS.saveCats(); S.sheet = null; go({ v: "catalog", id }); }
  const saveFile = (name, v, m) => invoke("save_file", { name, text: JSON.stringify(v, null, 2) }).then((ok) => ok && toast(m)).catch(oops);
  function move(s, d) { const l = active().sort((a, b) => rank(a) - rank(b)), i = l.indexOf(s); if (!l[i + d]) return; [l[i], l[i + d]] = [l[i + d], l[i]]; S.set.order = l; FS.save(); render(1); }
  const draws = (v) => new Promise((ok, no) => { const i = new Image(); i.onload = () => { const c = document.createElement("canvas"); c.width = c.height = 256; c.getContext("2d").drawImage(i, 0, 0, 256, 256); try { ok(c.toDataURL("image/png").split(",")[1]); } catch (e) { no(e); } }; i.onerror = () => no("That icon couldn't be drawn."); i.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(StoreIcons.svg("bag", { variant: v, size: 256 })); });
  FS.A = A;

  // ---- input ----
  app.addEventListener("click", (e) => { if (e.target.dataset.a === "bg") return A.close(); const b = e.target.closest("[data-a]"); if (!b || b.disabled || b.dataset.a === "bg") return; A[b.dataset.a]?.(b.dataset.v); });
  document.addEventListener("contextmenu", (e) => { const b = e.target.closest?.("[data-ctx]"); if (b) A.sheet("ctx:" + b.dataset.ctx); if (!/INPUT|TEXTAREA/.test(e.target.tagName)) e.preventDefault(); });
  app.addEventListener("input", (e) => {
    const t = e.target, v = t.value;
    if (t.id === "q") { S.q = v; draw(); search(); } else if (t.id === "nq") { S.q = v; if (cur().v !== "search") { S.stack = [{ v: "search" }]; S.tab = "search"; S.f = {}; render(); } else { $("#q", app).value = v; draw(); } search(); }
    else if (t.id === "lq") { S.f.lq = v; clearTimeout(sd); sd = setTimeout(() => render(1), 90); } else if (t.id === "pq") $("#pl", app).innerHTML = FS.pal(v); else if (t.id === "setq") { S.f.setq = v; $("#setl", app).innerHTML = FS.setList(); }
  });
  app.addEventListener("change", (e) => { const t = e.target, d = t.dataset; if (d.set) { S.set[d.set] = d.set === "ts" ? +t.value : t.value; FS.save(); render(1); } else if (d.sel) { S.f[d.sel] = t.value; render(1); } else if (d.sf) { S.sf[d.sf] = t.value; draw(); } });
  addEventListener("keydown", (e) => {
    const m = e.ctrlKey || e.metaKey, k = e.key.toLowerCase(), field = /INPUT|TEXTAREA|SELECT/.test(e.target.tagName);
    if (m && k === "k") { e.preventDefault(); A.sheet("pal"); } else if (m && k === ",") { e.preventDefault(); A.go("settings"); } else if (m && k === "f") { const n = ["lq", "setq", "q", "nq"].map((i) => document.getElementById(i)).find((n) => n?.offsetParent); if (n) { e.preventDefault(); n.focus(); n.select(); } } else if (m && k === "z" && undoFn && !field) A.undo(); else if (m && ["r", "p"].includes(k) || k === "f5") e.preventDefault();
    else if (e.key === "Escape" && S.sheet) A.close(); else if (e.key === "Escape" && !field) A.back(); else if (e.altKey && e.key === "ArrowLeft") A.back();
    else if (e.key === "Enter" && S.sheet && e.target.tagName === "INPUT") { const b = S.sheet === "pal" ? $("#pl button", app) : S.sheet === "addlink" ? $('.sheet [data-a="look"]', app) : $(".sheet .btn.pri:not([disabled]),.sheet .btn.dan", app); if (b) { e.preventDefault(); b.click(); } }
    else if (e.key === "Tab" && S.sheet) { const l = [...app.querySelectorAll(".sheet button,.sheet input,.sheet select")].filter((n) => !n.disabled), i = l.indexOf(document.activeElement); if (e.shiftKey ? i <= 0 : i === l.length - 1) { e.preventDefault(); l[e.shiftKey ? l.length - 1 : 0]?.focus(); } }
    else if (e.key.startsWith("Arrow") && !field && !m && !e.altKey) { // Arrow keys and remotes: go to the nearest control that way
      const c = document.activeElement, from = c && app.contains(c) && c !== app ? c.getBoundingClientRect() : null, l = [...app.querySelectorAll(S.sheet ? ".sheet button,.sheet select,.sheet input" : "button,select,input")].filter((n) => n !== c && n.offsetParent && !n.disabled); if (!from) return;
      const ux = { ArrowLeft: -1, ArrowRight: 1 }[e.key] || 0, uy = { ArrowUp: -1, ArrowDown: 1 }[e.key] || 0, cx = from.x + from.width / 2, cy = from.y + from.height / 2; let hit, bd = 1e9; l.forEach((n) => { const r = n.getBoundingClientRect(), dx = r.x + r.width / 2 - cx, dy = r.y + r.height / 2 - cy, al = dx * ux + dy * uy, ac = Math.abs(dx * uy) + Math.abs(dy * ux); if (al > 4 && al + ac * 2.2 < bd) { bd = al + ac * 2.2; hit = n; } }); if (hit) { e.preventDefault(); hit.focus(); hit.scrollIntoView({ block: "nearest" }); }
    }
  });
  addEventListener("offline", () => { S.online = false; render(1); }); addEventListener("online", () => { if (!S.online) reload(); });

  // ---- start ----
  (async () => {
    theme(); const [d, a, s] = await Promise.all([call("load").catch(() => ({})), call("about").catch(() => S.about), call("sources").catch(() => [])]);
    Object.assign(S.set, d.settings || {}); S.history = d.history || []; S.cats = d.catalogs || []; S.about = a; S.sources = s; S.first = !S.set.seen; theme(); render(); app.focus();
    if (S.set.news && S.set.news !== a.version && !S.first) call("details", { source: "link", id: "Lin8x/FluidStore" }).then((v) => { if (v.version === a.version && v.releases[0].text) { S.news = v.releases[0].text.replace(/^#+ /gm, "").replace(/\*\*/g, ""); S.sheet = "news"; render(1); } }).catch(() => {}); if (S.set.news !== a.version) { S.set.news = a.version; FS.save(); }
    const due = S.set.daily && Date.now() / 1000 - S.set.checked > 86400 * (.8 + Math.random() * .2);
    await Promise.all([loadFor(cur()), FS.loadDroid(), FS.loadFluid(false).then(FS.loadInstalled).then(() => render(1)), remotes()]); render(1);
    ft = Date.now(); await Promise.all([FS.loadFluid(true), FS.loadUpdates()]); if (due) { if (S.droid?.ready && S.droid.apps) await run("refresh", { source: "fdroid", name: "Android apps" }).then(() => FS.loadUpdates()); S.set.checked = Date.now() / 1000; FS.save(); await selfCheck(); } if (!S.sheet) render(1);
  })();
})();
