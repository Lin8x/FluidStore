// The screens are the real ones. This only stands in for the phone around them: the browser that installs a web app,
// and a web app that is open.
(() => {
  const { S, A, REG, esc, render } = FS, other = document.getElementById("other");
  const words = (id) => /mozilla/.test(id) ? { add: "Add app to Home screen", ok: "Add" } : { add: "Add to Home screen", ok: "Install" };
  const nameOf = (id) => (S.about.browsers.find((b) => b.id === id) || S.about.browsers[0]).name;
  const page = (c) => `<div class="site"><img src="${c.icon}" alt=""><b>${esc(c.name)}</b><div class="sk2" style="height:210px"></div><div class="sk2" style="height:20px;width:70%"></div><div class="sk2" style="height:210px"></div></div>`;
  const on = (q, f) => { const n = other.querySelector(q); if (n) n.onclick = f; };
  function browser(k, by, step) {
    const c = REG[k], w = words(by), host = esc(new URL(c.from[0].id).hostname); other.hidden = false;
    other.innerHTML = `<div class="bar"><div>${host}</div><button class="dots${step ? "" : " hint"}">⋮</button></div>${page(c)}` +
      (step === 1 ? `<div class="menu"><button>New tab</button><button>History</button><button>Share</button><button class="hint nx">${w.add}</button><button>Settings</button></div>` : "") +
      (step === 2 ? `<div class="ask"><div><b>${w.ok === "Add" ? "Add to Home screen" : "Install app"}</b><div class="r"><img src="${c.icon}" alt=""><span>${esc(c.name)}<br><small>${host}</small></span></div><div class="b"><button>Cancel</button><button class="hint nx">${w.ok}</button></div></div></div>` : "") +
      (step === 3 ? `<div class="gone"><span>${esc(c.name)} is installed</span><button class="nx">Back to FluidStore</button></div>` : "");
    on(".dots", () => browser(k, by, 1)); on(".nx", () => { if (step < 3) browser(k, by, step + 1); else other.hidden = true; });
  }
  const go = A.wgo; A.wgo = async (k) => { await go(k); browser(k, window.__log.filter((x) => JSON.stringify(x).includes("web_visit")).map((x) => JSON.stringify(x).match(/"browser":"([^"]*)"/)?.[1]).pop() || "", 0); };
  const open = A.open; A.open = async (k) => {
    const c = REG[k]; if (!k.startsWith("web:") || !c) return open(k);
    const w = (await FS.call("details", { source: "web", id: c.from[0].id })).way || {}; other.hidden = false;
    other.innerHTML = (w.full ? "" : `<div class="bar"><button class="nx" aria-label="Close">✕</button><b style="flex:1">${esc(c.name)}</b><span class="dots">⋮</span></div>`) + page(c) + `<div class="gone"><span>${w.full ? "Full screen" : "Small bar on top"}, in ${esc(nameOf(w.browser))}</span><button class="nx">Leave</button></div>`;
    other.querySelectorAll(".nx").forEach((n) => (n.onclick = () => (other.hidden = true)));
  };
  // The stand-in engine lists installed web apps without their picture. The real one has it.
  setInterval(() => { let n = 0; for (const x of S.inst || []) if (x.source === "web" && !x.icon) { x.icon = REG["web:" + x.id]?.icon; n += !!x.icon; } if (n) render(1); }, 60);
  const first = setInterval(() => { if (!S.inst || !document.querySelector(".nav")) return; clearInterval(first); A.root("web"); }, 80);
})();
