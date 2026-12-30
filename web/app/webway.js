// Web apps on a phone: two ways to get one, and which browser runs them.
// Simple, the default: one press, FluidStore makes the app, and the browser shows a small bar on top.
// Full screen: the browser installs it after three presses. Only a browser can leave its own bar away.
(() => {
  const { S, A, P, g, esc, icon, tile, REG, render, call, toast, own } = FS, { act } = FS.ui;
  /** What is being chosen for one web app that is already here. Everything else goes by the settings. */
  let one = null;
  const all = () => S.about.browsers || [], by = () => one ? one.by : S.set.webby, picked = () => all().find((b) => b.id === by()), now = () => picked() || all()[0] || { id: "", name: S.about.browser || "your browser" };
  const full = () => FS.phone() && (one ? one.full : S.set.webway === "full") && all().length > 0;
  /** What is known about a browser: the words in its menu, and whether a bar stays on top. */
  const facts = ({ id }) => /^org\.mozilla\./.test(id) ? { add: "Add app to Home screen", ok: "Add" } : { add: "Add to Home screen", ok: "Install", bar: id === "app.vanadium.browser", none: id === "com.android.chrome", other: !["com.android.chrome", "app.vanadium.browser"].includes(id) };
  const mine = (b) => b.id === all()[0]?.id ? "Your phone's browser" : "The browser you picked";
  const opt = (on, a, v, ic, t, tag, d) => `<button class="opt${on ? " on" : ""}" ${act(a, v)} aria-pressed="${on}">${ic}<span><b>${t}</b>${tag ? ` <span class="tag">${tag}</span>` : ""}<span class="sm mut" style="display:block">${d}</span></span>${on ? g("check") : ""}</button>`;
  const row = (from, on) => { const b = now(); return `<button class="opt${on ? " on" : ""}" ${act("wpick", from)}>${tile("globe", "blue", 34)}<span><b>${esc(b.name)}</b><span class="sm mut" style="display:block">${mine(b)}</span></span><span class="acc sm">Change</span></button>`; };
  const ways = (from) => opt(!full(), "wset", "simple", tile("download", "blue", 34), "Simple", "Recommended", "Press Get and it's done. A small bar with the site's name stays on top.") +
    opt(full(), "wset", "full", tile("smartphone", "green", 34), "Full screen", "", "No bar on top. Your browser installs it, and you press three things there.") + (all().length ? `<div class="gh">Browser</div>${row(from)}` : "");

  const nameOf = (id) => (all().find((b) => b.id === id) || (id ? { name: "a browser that is gone" } : all()[0]))?.name || "your browser";
  const wayOf = (c, o = own(c), x = S.page[c.key]?.v || {}) => o ? { full: !!x.way?.full, by: x.way?.browser || "" } : { full: S.set.webway === "full", by: S.set.webby };
  /** Whether the choice on screen differs from how this web app is now. Chrome's own apps don't say a browser. */
  const differs = (c) => { const w = wayOf(c); return w.full !== full() || (w.by || !w.full) && (w.by || all()[0]?.id) !== now().id; };

  P.webWay = () => `${ways("set")}<p class="mut sm" style="margin-top:12px">Web apps you already have stay as they are.</p>`;
  /** The line on top of the web apps, and the browser named there. */
  Object.assign(FS, { webFull: full, webBy: by,
    /** Asks again how a web app opens, after something changed. */
    webFacts: async (k) => { const v = await call("details", { source: "web", id: REG[k].from[0].id }).catch(() => null); if (v && S.page[k]) S.page[k].v.way = v.way; },
    /** What comes before a web app is installed: the question, once, or the three presses. */
    webSheet: () => !FS.phone() || !all().length ? "" : S.set.webask && !one ? "wfirst" : full() ? "winst" : "",
    /** The line on a web app's page. */
    webHow: (c, o, x) => {
      if (!FS.phone() || !all().length || o && !x.way) return "";
      const w = wayOf(c, o, x);
      return `<div class="list" style="margin-top:14px">${FS.ui.li(tile("globe", "blue"), w.full ? "Full screen" : "Simple, small bar on top", `${o ? "Opens with" : "Will open with"} ${esc(nameOf(w.by))}`, `<span class="acc sm">Change</span>`, act("whow", c.key))}</div>`;
    }, webBrowser: () => FS.phone() ? now().name : S.about.browser, webRow: () => !FS.phone() || !all().length ? "" : `<div class="list" style="margin-bottom:14px">${FS.ui.li(tile("globe", "blue"), full() ? "Full screen" : "Simple, one press", `How web apps open · ${esc(now().name)}`, `<span class="acc sm">Change</span>`, act("sheet", "wway"))}</div>` });

  let going = null; // The web app that the browser is installing right now.
  Object.assign(A, {
    wset: (v) => { if (one) one.full = v === "full"; else { S.set.webway = v; if (!S.sheet?.startsWith("wfirst")) S.set.webask = false; FS.save(); } render(1); },
    whow: (k) => { const c = REG[k], w = wayOf(c); one = own(c) ? { k, ...w } : null; S.sheet = "whow:" + k; render(1); },
    wfirst: (k) => { S.set.webask = false; FS.save(); S.sheet = null; render(1); A.get(k); },
    /** Another browser only needs one press. Everything else takes the web app off and gets it again. */
    wchange: async (k) => {
      const c = REG[k], o = own(c), was = wayOf(c), want = one; S.sheet = null; render(1); if (!o || !want) return;
      if (was.full || want.full) { const r = await FS.run("remove", o, c); if (r !== "done") { one = null; return; } if (S.left) { S.left = 0; toast(`Drag the old ${c.name} icon off your home screen`); } }
      one = want; if (full()) { S.sheet = "winst:" + k; return render(1); }
      const j = FS.run("install", c.from[0], c); one = null; if (await j === "done") { await FS.webFacts(k); render(1); toast(`${c.name} opens with ${nameOf(want.by)} now`); }
    },
    wpick: (from) => { S.sheet = "wbrow:" + from; render(1); },
    wuse: (v) => { const i = v.indexOf("|"), id = v.slice(0, i), from = v.slice(i + 1); const b = id === all()[0]?.id ? "" : id; if (one) one.by = b; else { S.set.webby = b; FS.save(); } S.sheet = from === "set" ? null : from; render(1); },
    wsimple: (k) => { if (one) one.full = false; else { S.set.webway = "simple"; FS.save(); } S.sheet = null; render(1); A.get(k); one = null; },
    wgo: async (k) => { const c = REG[k], b = now(); going = { k, b: b.id }; try { await call("web_visit", { id: c.from[0].id, browser: b.id }); S.sheet = "wdone:" + k; render(1); } catch (e) { going = null; FS.oops(e); } },
    wyes: async (k) => { const c = REG[k], by = going?.b || now().id; going = null; S.sheet = null; try { await call("web_added", { id: c.from[0].id, name: c.name, browser: by }); await FS.loadInstalled(); one = null; await FS.webFacts(k); toast(`${c.name} is ready`); } catch (e) { FS.oops(e); } render(1); },
    wagain: (k) => { going = null; S.sheet = "winst:" + k; render(1); },
  });
  const close = A.close; A.close = () => { going = one = null; close(); };

  /** Chrome tells Android when it is done, which can take a minute. Then nobody has to be asked. */
  let looking = 0;
  document.addEventListener("visibilitychange", async () => {
    if (document.hidden || !FS.phone()) return;
    // Browsers come and go, too.
    call("about").then((a) => { S.about = a; }).catch(() => {});
    if (!going || looking) return; looking = 1;
    for (let i = 0; i < 20 && going && !document.hidden; i++) {
      const { k } = going; await FS.loadInstalled().catch(() => {});
      if (going && REG[k] && own(REG[k])) { going = one = null; if (S.sheet === "wdone:" + k) S.sheet = null; await FS.webFacts(k); render(1); toast(`${REG[k].name} is ready`); break; }
      await new Promise((ok) => setTimeout(ok, 3000));
    }
    looking = 0;
  });

  const sheets = P.sheets; P.sheets = (id, c, p, h, foot) => ({ ...sheets(id, c, p, h, foot),
    wway: () => h("How web apps open", "For the next ones you get") + ways("wway") + `<div class="row2" style="justify-content:flex-end;margin-top:16px"><button class="btn pri" ${act("close")}>Done</button></div>`,
    wfirst: () => h(`How should ${esc(c.name)} open?`, "Asked once. Each web app's page can change it", icon(c, 44)) + ways("wfirst:" + id) + foot(`<button class="btn pri" ${act("wfirst", id)}>Get ${esc(c.name)}</button>`),
    whow: () => h(`How ${esc(c.name)} opens`, own(c) ? "Only for this web app" : "For this one and the next ones you get", icon(c, 44)) + ways("whow:" + id) +
      (!own(c) ? `<div class="row2" style="justify-content:flex-end;margin-top:16px"><button class="btn pri" ${act("close")}>Done</button></div>` : !differs(c) ? foot() :
        `<p class="mut sm" style="margin-top:12px">${wayOf(c).full || full() ? "FluidStore takes it off your phone and gets it again. You stay signed in when the browser stays the same." : "Android may ask you once. Sign-ins belong to a browser, so you may have to sign in again."}</p>` + foot(`<button class="btn pri" ${act("wchange", id)}>Change it</button>`)),
    wbrow: () => h("Which browser runs web apps?", "FluidStore remembers it for the next ones") + all().map((b, i) => { const f = facts(b), on = b.id === now().id; return opt(on, "wuse", b.id + "|" + id, tile("globe", "blue", 34), esc(b.name), i ? "" : "Your phone's browser", full() ? f.bar ? "May keep a thin bar on top" : f.none ? "No bar on top" : "" : ""); }).join("") + `<p class="mut sm" style="margin-top:12px">You can change this any time, here and in Settings. Web apps you already have stay as they are.</p>`,
    winst: () => {
      const b = now(), f = facts(b), pic = [`<span>${esc(new URL(c.from[0].id).hostname)}</span><em>⋮</em>`, `<span><em>${f.add}</em></span>`, `<span>Cancel</span><em>${f.ok}</em>`];
      return h(`Get ${esc(c.name)}`, "Your browser installs it, so your sign-ins come along", icon(c, 44)) + row("winst:" + id, 1) +
        (f.bar ? `<p class="mut sm" style="margin-top:10px">${esc(b.name)} may keep a thin bar at the top.</p>` : f.other ? `<p class="mut sm" style="margin-top:10px">The words can be a little different in ${esc(b.name)}.</p>` : "") +
        `<ol class="steps3">${["Press the three dots", `Press “${f.add}”`, `Press “${f.ok}”`].map((t, i) => `<li><i>${i + 1}</i><div><b>${t}</b>${i === 2 ? `<span class="mut sm" style="display:block">If it asks again, press it again</span>` : ""}<div class="pic" aria-hidden="true">${pic[i]}</div></div></li>`).join("")}</ol>
        <button class="link" style="margin-top:14px" ${act("wsimple", id)}>Too many steps? Get it the simple way</button>` + foot(`<button class="btn pri" ${act("wgo", id)}>Open it in ${esc(b.name)}</button>`);
    },
    wdone: () => h(`Is ${esc(c.name)} on your home screen?`, "It can take a minute to appear", icon(c, 44)) + `<p>Then FluidStore lists it with your other apps, and you can open it from here too.</p><button class="link" style="margin-top:14px" ${act("wagain", id)}>Show me the steps again</button>` + `<div class="row2" style="justify-content:flex-end;margin-top:16px"><button class="btn" ${act("close")}>Not yet</button><button class="btn pri" ${act("wyes", id)}>Yes, it's there</button></div>`,
  });
})();
