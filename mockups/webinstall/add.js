// What this mockup adds to the real screens: two ways to get a web app, and a choice of browser for both.
// Simple, the default: one press, FluidStore makes the app, and the browser shows a small bar on top.
// Full screen: the browser installs it after three presses, without the bar.
(() => {
  const { S, A, P, g, esc, icon, REG, render } = FS, { act, li } = FS.ui, V = FS.V, other = document.getElementById("other");
  // `bar`: whether this browser is known to open installed sites without its bar.
  const B = [{ n: "Chrome", d: "Google's own", bar: false, c: "blue" }, { n: "Vanadium", d: "Comes with GrapheneOS", bar: true, c: "teal" }, { n: "Firefox", d: "Open source, not based on Chrome", bar: false, c: "orange", add: "Add app to Home screen", ok: "Add" }];
  let mine = 0, use = 0, full = false; const how = {}; const words = (b) => ({ add: "Add to Home screen", ok: "Install", ...b });
  const pic = (b, k, u) => k === 0 ? `<div class="pic"><span>${u}</span><em>⋮</em></div>` : k === 1 ? `<div class="pic"><span><em>${words(b).add}</em></span></div>` : `<div class="pic"><span>Cancel</span><em>${words(b).ok}</em></div>`;
  const get = A.get, open = A.open;
  A.get = (k) => { if (REG[k]?.type !== "web") return get(k); if (!full) { how[k] = false; return get(k); } S.sheet = "winst:" + k; render(1); };
  A.wway = () => { S.sheet = "wway"; render(1); };
  A.wset = (v) => { full = v === "full"; render(1); };
  A.wsimple = (k) => { full = false; S.sheet = null; A.get(k); };
  const web = V.web; V.web = (e) => web(e).replace(/opened with \w+/, `opened with ${B[use].n}`).replace(/\n\s+/, () => `<div class="list" style="margin-bottom:14px">${li(FS.tile("globe", B[use].c), full ? "Full screen" : "Simple, one press", `How web apps open · ${B[use].n}`, `<span class="acc sm">Change</span>`, act("wway"))}</div>`);
  A.wpick = (k) => { S.sheet = "wbrow:" + k; render(1); };
  A.wuse = (v) => { const [i, k] = v.split("|"); use = +i; S.sheet = k ? "winst:" + k : "wway"; render(1); };
  A.wgo = (k) => { S.sheet = null; render(1); browser(k, 0); };
  A.open = (k) => k.startsWith("web:") && REG[k] ? site(REG[k]) : open(k);
  const opt = (on, a, v, gl, col, t, tag, d) => `<button class="opt${on ? " on" : ""}" ${act(a, v)} aria-pressed="${on}">${FS.tile(gl, col, 34)}<span><b>${t}</b>${tag ? ` <span class="tag">${tag}</span>` : ""}<span class="sm mut" style="display:block">${d}</span></span>${on ? g("check") : ""}</button>`;
  const sheets = P.sheets; P.sheets = (id, c, p, h, foot) => ({ ...sheets(id, c, p, h, foot),
    wway: () => h("How web apps open", "For the next ones you get") +
      opt(!full, "wset", "simple", "download", "blue", "Simple", "Recommended", "Press Get and it's done. A small bar with the site's name stays on top.") +
      opt(full, "wset", "full", "smartphone", "green", "Full screen", "", "No bar on top. Your browser installs it, and you press three things there.") +
      `<div class="gh">Browser</div><button class="opt" ${act("wpick", "")}>${FS.tile("globe", B[use].c, 34)}<span><b>${B[use].n}</b><span class="sm mut" style="display:block">${use === mine ? "Your phone's browser" : "The browser you picked"}</span></span><span class="acc sm">Change</span></button><div class="row2" style="justify-content:flex-end;margin-top:16px"><button class="btn pri" ${act("close")}>Done</button></div>`,
    winst: () => { const b = B[use]; return h(`Get ${esc(c.name)}`, "Your browser installs it, so your sign-ins come along", icon(c, 44)) +
      `<button class="opt on" ${act("wpick", id)}>${FS.tile("globe", b.c, 34)}<span><b>${b.n}</b><span class="sm mut" style="display:block">${use === mine ? "Your phone's browser" : "The browser you picked"}</span></span><span class="acc sm">Change</span></button>
      ${b.bar ? `<p class="mut sm" style="margin-top:10px">${b.n} may keep a thin bar at the top.</p>` : ""}
      <ol class="steps3">${["Press the three dots", `Press “${words(b).add}”`, `Press “${words(b).ok}”`].map((t, k) => `<li><i>${k + 1}</i><div><b>${t}</b>${pic(b, k, esc(new URL(c.from[0].id).hostname))}</div></li>`).join("")}</ol>
      <button class="link" style="margin-top:14px" ${act("wsimple", id)}>Too many steps? Get it the simple way</button>` + foot(`<button class="btn pri" ${act("wgo", id)}>Open it in ${b.n}</button>`); },
    wbrow: () => h("Which browser runs web apps?", "FluidStore remembers it for the next ones") + B.map((b, i) => `<button class="opt${i === use ? " on" : ""}" ${act("wuse", i + "|" + id)} aria-pressed="${i === use}">${FS.tile("globe", b.c, 34)}<span><b>${b.n}</b>${i === mine ? ` <span class="tag">Your phone's browser</span>` : ""}<span class="sm mut" style="display:block">${b.d} ${full ? b.bar ? " · may keep a thin bar" : " · no bar on top" : ""}</span></span>${i === use ? g("check") : ""}</button>`).join("") + `<p class="mut sm" style="margin-top:12px">You can change this any time, here and in Settings. Web apps you already have stay as they are.</p>`,
  });
  const page = (c) => `<div class="site"><img src="${c.icon}" alt=""><b>${esc(c.name)}</b><div class="sk2" style="height:210px"></div><div class="sk2" style="height:20px;width:70%"></div><div class="sk2" style="height:210px"></div></div>`;
  const on = (q, f) => { const n = other.querySelector(q); if (n) n.onclick = f; };
  function browser(k, step) {
    const c = REG[k], b = B[use], w = words(b); other.hidden = false;
    other.innerHTML = `<div class="bar"><div>${esc(new URL(c.from[0].id).hostname)}</div><button class="dots${step ? "" : " hint"}">⋮</button></div>${page(c)}` +
      (step === 1 ? `<div class="menu"><button>New tab</button><button>History</button><button>Share</button><button class="hint nx">${w.add}</button><button>Settings</button></div>` : "") +
      (step === 2 ? `<div class="ask"><div><b>${w.ok === "Add" ? "Add to Home screen" : "Install app"}</b><div class="r"><img src="${c.icon}" alt=""><span>${esc(c.name)}<br><small>${esc(new URL(c.from[0].id).hostname)}</small></span></div><div class="b"><button>Cancel</button><button class="hint nx">${w.ok}</button></div></div></div>` : "") +
      (step === 3 ? `<div class="gone"><span>${esc(c.name)} is installed</span><button class="nx">Back to FluidStore</button></div>` : "");
    on(".dots", () => browser(k, 1)); on(".nx", () => step < 3 ? browser(k, step + 1) : done(k));
  }
  async function done(k) { how[k] = true; other.hidden = true; S.sheet = null; const c = REG[k]; get(k); while (!S.instMap[k]) await new Promise((r) => setTimeout(r, 80)); S.toast = null; FS.toast(`${c.name} is ready, in ${B[use].n}`); render(1); }
  function site(c) { other.hidden = false; const f = how[c.key]; other.innerHTML = (f ? "" : `<div class="bar"><button class="nx" aria-label="Close">✕</button><b style="flex:1">${esc(c.name)}</b><span class="dots">⋮</span></div>`) + page(c) + `<div class="gone"><span>${f ? "Full screen: no bar on top." : "Simple: a small bar on top."}</span><button class="nx">Leave</button></div>`; other.querySelectorAll(".nx").forEach((n) => (n.onclick = () => (other.hidden = true))); }
  // The stand-in engine lists installed web apps without their picture. The real one has it.
  setInterval(() => { let n = 0; for (const x of S.inst || []) if (x.source === "web" && !x.icon) { x.icon = REG["web:" + x.id]?.icon; n += !!x.icon; } if (n) render(1); }, 60);
  const go = setInterval(() => { if (!FS.S.inst || !document.querySelector(".nav")) return; clearInterval(go); FS.A.root("web"); }, 80);
})();
