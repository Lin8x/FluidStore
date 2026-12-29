// FluidStore's window: what an app can reach, how well it is held back, and where it comes from.
"use strict";
(() => {
  const { $, app, esc, g, num, S, REG, keyOf, card, src, own, best, enabled, icon, tile, call, V, P, render } = FS, A = FS.A;
  const { act, li, sw, sech, head, back, empty, skel, menu, nothing } = FS.ui, cur = () => S.stack[S.stack.length - 1];
  // name, symbol, color, weight, group, what it means, what could go wrong
  const W = {
    camera: ["Camera", "camera", "ink", 3, "You", "Take pictures and video.", "It could watch while it is open."],
    mic: ["Microphone", "mic", "pink", 3, "You", "Hear what is said near the device.", "It could record while it is open."],
    location: ["Location", "map-pin", "green", 3, "You", "Know where you are.", "Over time that shows where you live and work."],
    contacts: ["Contacts", "contact", "orange", 3, "You", "Read the people you know.", "Their numbers and addresses could be sent away."],
    calendar: ["Calendar", "calendar", "red", 2, "You", "Read and change your appointments.", "It could see where you will be and who you meet."],
    sms: ["Text messages", "message-circle", "green", 4, "You", "Read or send text messages.", "It could read login codes, or send texts that cost money."],
    calls: ["Calls", "phone", "green", 3, "You", "See or make phone calls.", "It could see who you talk to and when."],
    health: ["Body and activity", "heart", "red", 3, "You", "Read steps, heart rate and movement.", "That says a lot about your health."],
    screen: ["Your screen", "monitor", "indigo", 4, "You", "Record other windows, not only its own.", "It could read messages and bank pages."],
    keys: ["What you type", "keyboard", "ink", 4, "You", "On X11, every app with a window can read the keyboard.", "A bad app could read passwords. A Wayland desktop stops this."],
    home: ["All your files", "folder", "sky", 4, "Files", "Read and change everything you keep here.", "That includes photos, papers and saved passwords."],
    docs: ["Some of your folders", "file-text", "sky", 2, "Files", "Read and change folders such as Documents, Downloads or Pictures.", "It could change or delete what you keep there."],
    picked: ["Files you pick", "folder-open", "teal", 0, "Files", "Only a file you choose in the open window.", "Nothing else. This is the safest way."],
    removable: ["USB sticks and drives", "usb", "gold", 2, "Files", "Read and change drives you plug in.", "Backups on them could be changed."],
    net: ["Internet", "globe", "blue", 1, "Connections", "Connect to any address.", "Whatever it can read, it could also send away."],
    lan: ["Devices in your network", "network", "indigo", 1, "Connections", "Find printers, TVs and other devices at home.", "It could reach ones without a password."],
    bt: ["Bluetooth", "bluetooth", "blue", 1, "Connections", "Use Bluetooth devices nearby.", "Nearby devices can tell where you are."],
    apps: ["Your list of apps", "layout-grid", "purple", 1, "System", "See every app you have.", "The list can tell a lot about you."],
    overlay: ["Draw over other apps", "layers", "orange", 3, "System", "Show things on top of other apps.", "It could cover a button with a false one."],
    installs: ["Install other apps", "download", "blue", 2, "System", "Hand Android an app to install. Android still asks you.", "It could offer you a bad app."],
    notify: ["Notifications", "bell", "red", 0, "System", "Show you messages.", "Only annoying ones."],
    auto: ["Start by itself", "power", "gold", 1, "System", "Open when the device starts and keep running.", "It works while you don't notice."],
    gpu: ["Graphics card", "cpu", "purple", 0, "System", "Draw quickly.", "Very little."],
    devices: ["Every device", "plug-zap", "red", 3, "System", "Controllers, cameras, security keys and more, all at once.", "It's wider than most apps need."],
    escape: ["Programs outside its box", "lock-open", "red", 9, "System", "Start any command on your computer as you.", "The box doesn't protect you from this app."],
    root: ["Administrator while installing", "key-round", "red", 5, "System", "Its install steps run with full rights.", "A bad package could change the system itself."],
  };
  const NAMES = ["Not known yet", "Locked down", "Contained", "Some reach", "Wide reach", "Full access"], SHORT = ["", "Locked", "Boxed", "Some", "Wide", "Full"], LOOKS = ["shield", "shield-check", "shield-check", "shield", "shield-alert", "lock-open"];
  const SAY = ["Its source doesn't say what it can reach before it is installed.", "It can only reach what you hand it.", "It stays in its box and has a few things it needs.", "It stays in its box, but some of what it can reach is personal.", "It has a box with big openings. Check the red ones.", "Nothing holds it back. It can do whatever you can do."];
  const BOX = { flatpak: "Flatpak box", snap: "Snap box", android: "Android's box", browser: "Inside the browser", container: "Container" }, WORD = { yes: "Can", ask: "Asks you first", no: "Can't" }, word = (r, s) => r.box === "snap" && s === "ask" ? "Wants it" : WORD[s];
  /** 1 to 5, or 0 when nobody can say. Something it still has to ask for counts for less, and for nothing once it is here. */
  const level = (r, here) => !r ? 0 : r.box === "browser" ? 2 : r.box === "container" ? 3 : !r.perms ? 0 : r.box === "" || r.box === "classic" || r.perms.escape?.[0] === "yes" ? 5 : ((t) => t < 2 ? 1 : t < 5 ? 2 : t < 10 ? 3 : 4)(Object.entries(r.perms).reduce((s, [k, q]) => s + (q[0] === "yes" ? 1 : q[0] === "ask" && r.box === "android" && !here ? .5 : 0) * W[k][3], 0));
  const from = (c) => (cur().id === c.key && S.instMap[cur().k]) || own(c) || best(c) || c.from[0], at = (c) => { const p = from(c); return `${own(c) ? "+" : ""}${keyOf(p)}`; };
  const get = (c) => S.reach?.[at(c)], tone = (s, k) => s === "yes" && W[k][3] < 2 ? "mut" : s;
  async function load(c, again) { if (!c) return;
    const k = at(c), p = from(c); S.reach ||= {}; if (S.reach[k] && !again) return;
    if (!S.reach[k]) S.reach[k] = { wait: 1 };
    S.reach[k] = await call("reach", { source: p.source, id: p.id, origin: p.origin || "", dev: c.dev || S.page[c.key]?.v?.dev || "", here: !!own(c) }).catch((e) => ({ why: String(e) }));
    if (cur().id === c.key && !S.sheet) render(1);
  }
  FS.loadReach = load;

  // ---- pieces ----
  const steps = (l) => [1, 2, 3, 4, 5].map((i) => `<i class="${l && i <= l ? "on" : ""}"></i>`).join("");
  function levelBox(c, r, small) {
    const l = level(r, !!own(c)), top = Object.entries(r.perms || {}).filter(([k, q]) => q[0] === "yes" && W[k][3] > 1).sort((p, q) => W[q[0]][3] - W[p[0]][3]), t = top.slice(0, l === 5 && !BOX[r.box] ? 0 : 4);
    return `<div class="lvl l${l}"><div class="dial"><svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="44"/><circle class="v" cx="50" cy="50" r="44" stroke-dasharray="276.5" stroke-dashoffset="${276.5 * (1 - l / 5)}"/></svg>${g(LOOKS[l])}</div><div><h3>${NAMES[l]}</h3><p class="mut sm">${SAY[l]}</p>${l ? `<div class="steps5" role="img" aria-label="Level ${l} of 5">${steps(l)}</div><div class="names" aria-hidden="true">${SHORT.slice(1).map((s, i) => i + 1 === l ? `<b>${s}</b>` : `<span>${s}</span>`).join("")}</div>` : ""}
      <div class="why">${BOX[r.box] ? `<span class="tag good">${BOX[r.box]}</span>` : `<span class="tag bad">No box around it</span>`}${t.map(([k]) => `<button class="tag bad" ${act("rjump", c.key + "|" + k)}>${W[k][0]}</button>`).join("")}${r.perms && !top.length ? `<span class="tag good">Nothing personal</span>` : ""}</div></div></div>`;
  }
  const glance = (c, r, l) => `<div class="glance">${l.filter((k) => r.perms[k]).map((k) => { const s = r.perms[k][0]; return `<button class="gl" ${act("rjump", c.key + "|" + k)}>${tile(W[k][1], W[k][2], 30)}<span><b>${W[k][0]}</b><span class="st ${tone(s, k)}">${word(r, s)}</span></span></button>`; }).join("")}</div>`;
  const KEYS = () => FS.phone() ? ["camera", "mic", "location", "contacts", "home", "net"] : ["camera", "mic", "screen", "keys", "home", "net"];
  const fact = ([ok, t, d]) => li(tile(ok ? "check" : "triangle-alert", ok ? "green" : "orange"), esc(t), esc(d));
  /** On every app's own page. */
  FS.ui.reachBox = (c) => {
    const r = get(c), more = r && !r.wait && !r.why; if (r?.why) return `<section class="sec">${sech("Security and privacy")}<p class="mut sm">${esc(r.why)}</p></section>`;
    return `<section class="sec rp">${sech("Security and privacy", more ? "See everything" : "", act("reach", c.key))}${!more ? `<div class="sk" style="height:150px"></div>` : `${levelBox(c, r)}${r.perms && level(r, own(c)) < 5 ? glance(c, r, KEYS()) : ""}${r.safe?.length ? `<div class="list" style="margin-top:10px">${r.safe.slice(0, 3).map(fact).join("")}${li(tile("shield-check", "blue"), "Everything about its security", "Each permission, who made it and who signed it", null, act("reach", c.key))}</div>` : ""}`}</section>`;
  };

  // ---- one app in full ----
  const SWITCH = { net: "network", home: "files", mic: "sound", devices: "devices", gpu: "graphics", bt: "bluetooth" };
  function perm(c, r, k) {
    const [name, gl, co, , , what, bad] = W[k], [s, raw] = r.perms[k], on = S.f.ro === k, o = own(c), can = o?.source === "flatpak" && SWITCH[k] && s !== "ask";
    return `<div class="perm${on ? " open" : ""}" id="p-${k}"><div class="ph">${tile(gl, co)}<button class="pn" ${act("ropen", k)} aria-expanded="${on}"><b>${name}</b><span>${what}</span></button><span class="dotst ${tone(s, k)}">${word(r, s)}</span>${can ? sw(s === "yes", "rset", c.key + "|" + k, name) : `<span class="chev">${g("chevron-right")}</span>`}</div>
      ${on ? `<div class="pd"><div><h4>What could go wrong</h4><p>${bad}</p></div>${raw ? `<div><h4>In the system's own words</h4><p class="mono">${esc(raw)}</p></div>` : ""}<p class="mut sm">${can ? "A change counts from the next time the app opens." : s === "ask" && r.box === "snap" ? "The app wants this. Whether it gets it is decided when it is installed." : s === "ask" ? "Your system shows a question before this happens, and you can say no." : s === "no" && raw ? "The app wants this, but it is turned off." : s === "no" ? "The app never asked for this." : !BOX[r.box] ? "An app without a box can't be limited one by one." : o && FS.phone() ? "You can change this in Android's settings." : "This is part of how the app works."}</p><button class="link sm" ${act("rwho", k)}>Which other apps can?</button></div>` : ""}</div>`;
  }
  V.reach = (e) => {
    const c = REG[e.id], dev = c?.dev || S.page[c?.key]?.v?.dev; if (!c) return `<div class="page">${back()}${empty("shield", "ink", "This app isn't loaded any more", "Search for it again.")}</div>`;
    const r = get(c), o = own(c), top = `${back()}<div class="head">${icon(c, 56)}<div><h1>${esc(c.name)}</h1><p class="mut">Security and privacy</p></div></div>`;
    if (!r || r.wait) return `<div class="page rp">${top}${skel(6)}</div>`; if (r.why) return `<div class="page rp">${top}<p class="mut">${esc(r.why)}</p></div>`;
    const q = r.perms || {}, f = S.f.rst || "", n = (s) => Object.values(q).filter((x) => x[0] === s).length, ks = Object.keys(W).filter((k) => q[k] && (!f || q[k][0] === f)), flat = !BOX[r.box] && c.from.find((p) => p.source === "flatpak" && enabled("flatpak"));
    const val = ([k, v]) => { const u = /^https?:/.test(v); return li("", esc(k), "", u ? g("external-link") : `<span class="${/key/i.test(k) ? "mono " : ""}fv">${esc(v)}</span>`, u ? act("url", v) : ""); };
    return `<div class="page rp">${top}${levelBox(c, r)}
      ${flat ? `<div class="note g" style="margin-top:12px">${g("shield-check")}<div><b>The Flatpak version runs in a box</b><div class="sm">It's the same app, and it only reaches what it lists.</div></div><button class="btn" ${act("sheet", (o ? "swap:" : "src:") + c.key + (o ? "|" + keyOf(flat) : ""))}>${o ? "Switch" : "Choose"}</button></div>` : ""}
      ${r.safe?.length ? `<section class="sec">${sech("How well it's protected")}<div class="list">${r.safe.map(fact).join("")}</div></section>` : ""}
      ${r.from?.length ? `<section class="sec">${sech("Where it comes from")}<div class="list">${(r.from.some(([k]) => k === "Maker") || !dev ? r.from : [["Maker", dev], ...r.from]).map(val).join("")}</div></section>` : ""}
      ${r.perms ? `<section class="sec">${sech("What it can reach", o && FS.phone() ? "Change" : "", act("rpage", c.key))}<div class="types" role="group" aria-label="Which ones">${[["", "All", Object.keys(q).length], ["yes", "Can", n("yes")], ["ask", r.box === "snap" ? "Wants it" : "Asks first", n("ask")], ["no", "Can't", n("no")]].filter((x) => x[2]).map(([v, t, x]) => `<button class="ty${f === v ? " on" : ""}" aria-pressed="${f === v}" ${act("rst", v)}><span>${t}</span><span class="n">${x}</span></button>`).join("")}</div>
        ${[["You", "About you"], ["Files", "Your files"], ["Connections", "Connections"], ["System", FS.phone() ? "Your phone" : "Your computer"]].map(([gr, t]) => { const l = ks.filter((k) => W[k][4] === gr); return l.length ? `<div class="gh">${t}</div><div class="list">${l.map((k) => perm(c, r, k)).join("")}</div>` : ""; }).join("")}${o?.source === "flatpak" ? `<button class="btn" style="margin-top:14px" ${act("rreset", c.key)}>Back to the app's defaults</button>` : ""}</section>` : ""}
      ${r.files?.length ? `<section class="sec">${sech("Which folders")}<div class="list">${r.files.map(([p, h]) => li(tile("folder", "sky"), `<span class="mono">${esc(p)}</span>`, "", h)).join("")}</div></section>` : ""}
      <div class="note" style="margin-top:18px">${g("circle-help")}<div><b>What FluidStore can't know</b><div class="sm">It sees what an app is allowed to do, not what it does with your data afterwards. The level measures reach. It doesn't say whether the maker is honest.</div></div></div></div>`;
  };

  // ---- every app at once ----
  const mine = () => (S.inst || []).filter((p) => ["app", "game", "android", "cli"].includes(p.type) && p.source !== "web");
  async function all() {
    const l = mine().slice(0, 600), r = await call("reach_all", { apps: l.map((p) => ({ source: p.source, id: p.id })) }).catch(() => []);
    S.reaches = Object.fromEntries(l.map((p, i) => [keyOf(p), r[i]])); if (cur().v === "permissions") render(1);
  }
  V.permissions = () => {
    const l = mine().map((p) => [p, S.reaches?.[keyOf(p)]]), f = S.f.rp, by = Object.keys(W).filter((k) => W[k][3]).map((k) => [k, l.filter(([, r]) => r?.perms?.[k]?.[0] === "yes")]).filter((x) => x[1].length), q = (S.f.lq || "").toLowerCase();
    const show = l.filter(([p, r]) => (!f || r?.perms?.[f]?.[0] === "yes") && p.name.toLowerCase().includes(q)).sort((a, b) => level(b[1], 1) - level(a[1], 1) || a[0].name.localeCompare(b[0].name)), full = l.filter(([, r]) => level(r, 1) === 5).length;
    const row = ([p, r]) => { const c = REG[keyOf(p)] || card(p), v = level(r, 1); return `<div class="arow">${icon(c, 44)}<button class="nm" ${act("reach", c.key)}><b>${esc(p.name)}</b><span class="s">${NAMES[v]}</span></button><span class="mini l${v}">${steps(v)}</span></div>`; };
    return `<div class="page rp">${head("App permissions", S.reaches ? `${num(l.length)} apps, ${full ? `${num(full)} with full access` : "none with full access"}` : "Looking at every app")}${!S.inst || !S.reaches ? skel(9) : `${FS.ui.fbar("Find an app", menu("rp", "Any permission", by.map(([k, x]) => [k, W[k][0], x.length])))}
      ${show.length ? `<div class="grid">${show.slice(0, S.f.x0 ? 600 : 60).map(row).join("")}</div>${show.length > 60 && !S.f.x0 ? `<button class="link" ${act("more", 0)}>Show all ${num(show.length)}${g("chevron-right")}</button>` : ""}` : nothing()}
      ${f || q ? "" : `<section class="sec">${sech("By permission")}<div class="list">${by.sort((a, b) => W[b[0]][3] - W[a[0]][3]).map(([k, x]) => li(tile(W[k][1], W[k][2]), W[k][0], `${num(x.length)} app${x.length === 1 ? "" : "s"} can`, null, act("rwho", k))).join("")}</div></section>`}`}</div>`;
  };
  FS.TITLES.permissions = "App permissions"; FS.TITLES.reach = "Security and privacy";

  // ---- buttons ----
  const jump = (k) => $("#p-" + k, app)?.scrollIntoView({ block: "center", behavior: S.set.motion === "Full" ? "smooth" : "auto" });
  Object.assign(A, {
    reach: (k) => FS.go({ v: "reach", id: k, k: cur().id === k ? cur().k : "" }), ropen: (k) => { S.f.ro = S.f.ro === k ? "" : k; render(1); }, rst: (v) => { S.f.rst = v; render(1); },
    rjump: (v) => { const i = v.lastIndexOf("|"), k = v.slice(i + 1); if (cur().v !== "reach") A.reach(v.slice(0, i)); S.f.rst = ""; S.f.ro = k; render(1); setTimeout(() => jump(k), 60); },
    rwho: (k) => { FS.go({ v: "permissions" }); S.f.rp = k; render(); }, rpage: (k) => { const p = own(REG[k]); if (p) call("app_page", { source: p.source, id: p.id }).catch(FS.oops); },
    rset: (v) => { const i = v.lastIndexOf("|"), c = REG[v.slice(0, i)], k = v.slice(i + 1), r = get(c), on = r.perms[k][0] !== "yes"; r.perms[k][0] = on ? "yes" : "no"; render(1); call("set_perm", { id: own(c).id, key: SWITCH[k], on }).then(() => load(c, 1)).catch((e) => { r.perms[k][0] = on ? "no" : "yes"; FS.oops(e); render(1); }); },
    rreset: (k) => call("reset_perms", { id: own(REG[k]).id }).then(() => { FS.toast("Back to the app's defaults"); load(REG[k], 1); }).catch(FS.oops),
    perms: (k) => { const p = S.instMap[k]; if (p) A.reach((REG[k] || card(p)).key); },
  });
  FS.arrive = Object.assign(FS.arrive || {}, { reach: (e) => load(REG[e.id]), permissions: all });
  // Android's switches change while someone is in its settings.
  document.addEventListener("visibilitychange", () => { const c = cur().v === "reach" && REG[cur().id]; if (!document.hidden && FS.phone() && c) FS.loadInstalled().then(() => load(c, 1)); });
})();
