def ed(p,l):
    s=open(p).read()
    for a,b in l:
        assert a in s,(p,a[:140]); s=s.replace(a,b,1)
    open(p,"w").write(s)
ed("crates/core/src/web.rs",[('''pub fn package(s: &Site) -> Package {''','''/// Browsers that can open web apps and that this computer can get, the best choice first. Chromium leads
/// on Linux because it is open source. Every id was checked in its store.
#[rustfmt::skip]
const BROWSERS: &[(&str, &[(&str, &str)])] = &[
    ("Chromium", &[("flatpak", "org.chromium.Chromium"), ("snap", "chromium"), ("dnf", "chromium"), ("pacman", "chromium"), ("zypper", "chromium"), ("apk", "chromium"), ("apt", "chromium")]),
    ("Chrome", &[("flatpak", "com.google.Chrome"), ("winget", "Google.Chrome"), ("choco", "googlechrome")]),
    ("Brave", &[("flatpak", "com.brave.Browser"), ("snap", "brave"), ("winget", "Brave.Brave"), ("choco", "brave")]),
    ("Edge", &[("flatpak", "com.microsoft.Edge"), ("winget", "Microsoft.Edge"), ("choco", "microsoft-edge")]),
    ("Vivaldi", &[("flatpak", "com.vivaldi.Vivaldi"), ("snap", "vivaldi"), ("winget", "Vivaldi.Vivaldi"), ("choco", "vivaldi")]),
];

/// `flathub` says whether Flatpak knows its big catalog, which is where these come from.
pub fn offers(r: &dyn Runner, flathub: bool) -> Vec<Package> {
    let can = |s: &str| {
        crate::sources::get(s).is_some_and(|x| r.has(x.program())) && (s != "flatpak" || flathub)
    };
    let l = BROWSERS.iter().filter_map(|(name, from)| {
        let (source, id) = from.iter().find(|(s, _)| can(s))?;
        Some(Package {
            source: source.to_string(),
            id: id.to_string(),
            name: name.to_string(),
            origin: if *source == "flatpak" { "flathub".into() } else { String::new() },
            what: "app".into(),
            ..Default::default()
        })
    });
    l.collect()
}

pub fn package(s: &Site) -> Package {'''),
('''    #[test]
    fn addresses_cannot''','''    #[test]
    fn browser_names_are_fine_as_arguments() {
        for (n, from) in BROWSERS {
            for (s, id) in *from {
                assert!(crate::sources::get(s).is_some() && crate::source::check_id(id).is_ok(), "{n} {s} {id}");
            }
        }
    }

    #[test]
    fn addresses_cannot''')])
ed("crates/core/src/app.rs",[('''            "feed" => Ok(self.feed(a)),''','''            "feed" => Ok(self.feed(a)),
            "browsers" => {
                let known = self.runner.has("flatpak") && {
                    let o = self.runner.read(&flatpak::remotes(), WAIT).unwrap_or_default();
                    flatpak::read_remotes(&o).as_array().is_some_and(|l| l.iter().any(|r| r["name"] == "flathub"))
                };
                Ok(json!(web::offers(&*self.runner, known)))
            }''')])
ed("apps/desktop/src-tauri/src/lib.rs",[('    "feed",\n','    "feed",\n    "browsers",\n')])
ed("web/app/views.js",[('''    if (!best(c)) return''','''    if (c.type === "web" && !o && needBrowser()) return `<button class="${k}" ${act("get", c.key)} aria-label="Get ${esc(c.name)}">Get</button>`;
    if (!best(c)) return'''),
('''  const ring = (p) =>''','''  /** Web apps are on, but nothing here can open them yet. */
  const needBrowser = () => !S.about.browser && !FS.phone() && !S.set.off.includes("web");
  FS.needBrowser = needBrowser;
  const ring = (p) =>'''),
('''<button class="btn pri" ${act("try", "browser")}>Find one</button></div>`}
        ${all.length ? fbar("Filter web apps"''','''<button class="btn pri" ${act("browser", "")}>Get one</button></div>`}
        ${all.length ? fbar("Filter web apps"'''),
('''yes: "Find one", a: act("try", "chromium"),''','''yes: "Get one", a: act("browser", ""),''')])
ed("web/app/actions.js",[('''      const c = REG[k], p = best(c); if (!p) return;
''','''      const c = REG[k]; if (c?.type === "web" && !own(c) && FS.needBrowser()) return A.browser(k); const p = best(c); if (!p) return;
'''),
('''if (!S.about.browser) { S.f.ww = "This needs Chrome, Chromium, Edge, Brave or Vivaldi on this computer."; return render(1); } ''',''),
('''S.sheet = null; go({ v: "app", id: c.key }); run("install", c.from[0], c); },
''','''S.sheet = null; go({ v: "app", id: c.key }); if (FS.needBrowser()) return A.browser(c.key); run("install", c.from[0], c); },
''') if '''S.sheet = null; go({ v: "app", id: c.key }); run("install", c.from[0], c); },
''' in open("web/app/actions.js").read() else ('''summary: h.hostname }); S.sheet = null; go({ v: "app", id: c.key }); run("install", c.from[0], c); }''','''summary: h.hostname }); S.sheet = null; go({ v: "app", id: c.key }); if (FS.needBrowser()) return A.browser(c.key); run("install", c.from[0], c); }'''),
('''    pickfile: (n) =>''','''    // Web apps need a browser. This gets one, and then the web app someone wanted in the first place.
    browser: async (k) => { S.br = { want: k, l: null, i: 0, why: "" }; S.sheet = "browser"; render(1); S.br.l = await call("browsers").catch(() => []); if (S.sheet === "browser") render(1); },
    brpick: (i) => { S.br.i = +i; render(1); },
    brgo: async () => {
      const b = S.br, p = b.l[b.i], c = card(p); b.busy = c.key; b.why = ""; const r = run("install", p, c); render(1); const x = await r; b.busy = "";
      if (x === "done") { await about(); if (S.about.browser) { if (S.sheet === "browser") S.sheet = null; render(1); toast(`${p.name} is ready`); if (b.want && REG[b.want]) run("install", REG[b.want].from[0], REG[b.want]); return; } b.why = `${p.name} is installed, but FluidStore doesn't see it yet. Close and open FluidStore once.`; }
      else if (x === "failed") b.why = S.fail[c.key] || "That didn't work."; if (S.sheet === "browser") render(1);
    },
    pickfile: (n) =>''')])
ed("web/app/pages.js",[('''  P.sheets = (id, c, p, h, foot) => ({''','''  P.sheets = (id, c, p, h, foot) => ({
    browser: () => {
      const b = S.br, w = REG[b.want], one = b.l?.[b.i], j = b.busy && FS.jobOf(REG[b.busy]);
      return h(w ? `${esc(w.name)} needs a browser first` : "Web apps need a browser", "FluidStore looked for Chrome, Chromium, Edge, Brave and Vivaldi and found none here", w ? icon(w, 44) : tile("globe", "sky", 44)) + `<p>A web app is a website in a window of its own, and one of these browsers draws that window. Firefox can't do that. You don't have to use it for anything else, and Firefox stays as it is.</p>${b.why ? `<div class="note b" style="margin-top:12px">${g("triangle-alert")}<div>${esc(b.why)}</div></div>` : ""}
        ${j ? `<div style="margin-top:14px">${jobCard(j)}</div>` : !b.l ? `<div class="sk" style="height:64px;margin-top:14px"></div>` : !b.l.length ? `<div class="note w" style="margin-top:14px">${g("info")}<div><b>None of this computer's sources has one</b><div class="sm">Get Chromium from its website, or turn on Flatpak in Sources. Then try again.</div></div><button class="btn" ${act("url", "https://www.chromium.org/getting-involved/download-chromium/")}>Open the website</button></div>` : `<div class="gh">Which one</div>${b.l.map((x, i) => `<button class="opt${i === b.i ? " on" : ""}" ${act("brpick", i)} aria-pressed="${i === b.i}">${tile("globe", ["blue", "green", "orange", "teal", "red"][i % 5], 34)}<span><b>${esc(x.name)}</b><span class="sm mut" style="display:block">${{ Chromium: "Open source, the base of the others", Chrome: "Google's own", Brave: "Open source, blocks ads by itself", Edge: "Microsoft's own", Vivaldi: "Many ways to change it" }[x.name] || ""} · from ${esc(FS.src(x.source).name)}</span></span>${i === b.i ? g("check") : ""}</button>`).join("")}`}` +
        (j ? `<div class="row2" style="justify-content:flex-end;margin-top:16px"><button class="btn" ${act("close")}>Keep going in the background</button></div>` : one ? foot(`<button class="btn pri" ${act("brgo")}>${g("download")}Get ${esc(one.name)}${w ? ` and ${esc(w.name)}` : ""}</button>`) : foot());
    },''')])
ed("web/tests/fake.js",[('''browser: q.has("nobrowser") || ph ? null : "Chrome"''','''browser: (q.has("nobrowser") && !gotBrowser) || ph ? null : "Chromium"'''),('''  let gh = false;''','''  let gh = false, gotBrowser = false;'''),
('''set_perm: () => null,''','''set_perm: () => null, browsers: () => [["flatpak", "org.chromium.Chromium", "Chromium"], ["flatpak", "com.brave.Browser", "Brave"]].map(([source, id, name]) => ({ source, id, name, type: "app", origin: "flathub" })),'''),
('''if (j.action === 'setup') droid.ready = true;''','''if (j.action === 'setup') droid.ready = true; if (/chromium/i.test(j.id) && j.action === "install") gotBrowser = true;''')])
ed("web/tests/e2e.mjs",[('''  const o = await open("?offline");''','''  const nb = await open("?nobrowser"); await nb.evaluate(() => FS.A.root("web")); await nb.click('[data-get="web:https://www.youtube.com/"] .get'); await nb.waitForSelector(".sheet .opt"); ok("a web app without a browser offers one", /YouTube needs a browser/.test(await nb.textContent(".sheet"))); await nb.click('[data-a="brgo"]'); await nb.waitForFunction(() => FS.S.instMap["web:https://www.youtube.com/"], null, { timeout: 9000 }); ok("gets it, and then the web app", (await nb.evaluate(() => window.__log.filter((x) => x[0] === "job").map((x) => x[1].args.source).join())) === "flatpak,web"); await nb.close();
  const o = await open("?offline");''')])
