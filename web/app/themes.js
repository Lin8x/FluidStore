// FluidStore's window: colors. A theme is a short list of colors; everything else is worked out from it.
"use strict";
(() => {
  const { S, root } = FS;
  /** The colors people can change, in the words the editor uses. */
  const COLORS = [["bg", "Window", "Behind everything"], ["bg2", "Sidebar and panels", "The list on the left and grouped settings"], ["card", "Cards", "Menus, choices and small boxes"], ["ink", "Text", "Names and headings"], ["mut", "Quiet text", "Descriptions and details"], ["line", "Lines", "Between rows and around boxes"], ["fill", "Buttons and fields", "Get, search and filters"], ["acc", "Links and icons", "Everything you can press"], ["accf", "Main buttons", "Update all, Next and switches"], ["good", "Good news", "Installed, safe, done"], ["warn", "Take care", "Notes and warnings"], ["bad", "Problems", "Errors and removing"]];
  const t = (n, dark, c) => ({ n, dark, c: Object.fromEntries(COLORS.map(([k], i) => [k, c.split(" ")[i]])) });
  const PRESETS = {
    light: t("Light", 0, "#ffffff #f5f5f7 #ffffff #1d1d1f #6a6a70 #dcdce1 #e9e9ee #0066cc #0071e3 #157f3b #8f5700 #c9252d"),
    dark: t("Dark", 1, "#1c1c1e #262628 #2c2c2e #f5f5f7 #a1a1a8 #3a3a3d #323236 #4da3ff #0071e3 #4cd471 #ffb340 #ff6961"),
    black: t("True black", 1, "#000000 #111113 #1c1c1e #f5f5f7 #9d9da4 #2e2e32 #242428 #4da3ff #0071e3 #30d158 #ffb340 #ff6961"),
    midnight: t("Midnight", 1, "#0d1424 #131c30 #1a2540 #e9eefb #97a6c6 #26324e #1f2b47 #7db0ff #3b6fe0 #5fd6a0 #f3bd62 #ff8a8a"),
    nord: t("Nord", 1, "#2e3440 #353c4a #3b4252 #eceff4 #b4bfd1 #465064 #434c5e #88c0d0 #4f7396 #a3be8c #ebcb8b #e59aa2"),
    dracula: t("Dracula", 1, "#282a36 #2f3140 #373a4d #f8f8f2 #aab2d5 #44475a #40435a #bd93f9 #7a4fd0 #50fa7b #ffb86c #ff7b7b"),
    mocha: t("Catppuccin", 1, "#1e1e2e #252537 #2c2c40 #cdd6f4 #a6adc8 #3b3d53 #363850 #89b4fa #4a6fc4 #a6e3a1 #f9e2af #f38ba8"),
    gruvbox: t("Gruvbox", 1, "#282828 #32302f #3a3735 #ebdbb2 #bdae93 #4a4441 #45403d #fabd2f #98620e #b8bb26 #fe8019 #fb6a56"),
    rose: t("Rosé Pine", 1, "#191724 #211e30 #28253a #e0def4 #a09bbd #393552 #322f49 #ebbcba #a34a68 #9ccfd8 #f6c177 #eb7e9f"),
    solar: t("Solarized dark", 1, "#002b36 #073642 #0c404d #e4ddc8 #93a7a8 #17505e #124855 #5fb4ec #1c6ea8 #a9bb1e #d9a514 #f07a6a"),
    forest: t("Forest", 1, "#101a14 #17241c #1e2e24 #e6f1e8 #9db5a3 #2b3f32 #26392d #7ddc9a #1f7d45 #7ddc9a #f0c265 #ff8f80"),
    ember: t("Ember", 1, "#1c1210 #271a17 #32221e #fbece6 #c4a79d #443029 #3c2a24 #ff9d6c #bf4a1c #7fd694 #ffc25c #ff8076"),
    paper: t("Paper", 0, "#faf6ee #f2ecdf #fffdf8 #2f2a22 #6f6656 #ded5c2 #e9e1d0 #8a4b16 #9c5518 #3d6f2c #8a5a00 #b3352a"),
    solight: t("Solarized light", 0, "#fdf6e3 #f3ebd5 #fffbef #17414c #5a6d72 #ddd3b8 #e9e0c6 #1a6da5 #1d74ae #5a6b00 #8a6500 #c62f2c"),
    sky: t("Sky", 0, "#f4f9ff #e8f1fc #ffffff #12243c #54688a #cfdef0 #dbe7f6 #0b62c4 #0f6bd2 #127544 #8a5600 #c02a36"),
    blossom: t("Blossom", 0, "#fff7fa #fdeaf1 #ffffff #3a1a28 #85596b #f1d3df #f8dfe8 #b8236a #c62c74 #1d7548 #8f5700 #c22222"),
  };
  const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)), hex = (a) => "#" + a.map((x) => Math.round(Math.max(0, Math.min(255, x))).toString(16).padStart(2, "0")).join("");
  const mix = (a, b, n) => hex(rgb(a).map((x, i) => x + (rgb(b)[i] - x) * n));
  const lum = (h) => { const [r, g, b] = rgb(h).map((x) => (x /= 255) <= .03928 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
  const contrast = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
  const okHex = (h) => /^#[0-9a-f]{6}$/i.test(h);
  const mine = (id) => S.set.themes.find((x) => x.id === id), get = (id) => PRESETS[id] || mine(id) || PRESETS.dark;
  const night = () => matchMedia("(prefers-color-scheme: dark)").matches;
  /** The id of the theme on screen now. */
  const now = () => S.set.theme === "system" ? (night() ? S.set.night : S.set.day) : S.set.theme;

  function vars(x) {
    const c = x.c, w = x.dark ? "#ffffff" : "#000000", soft = (k) => mix(c.bg, c[k], x.dark ? .2 : .14);
    return { ...c, fill2: mix(c.fill, w, x.dark ? .12 : .07), "acc-ink": contrast(c.accf, "#ffffff") >= 3.6 ? "#ffffff" : "#10131a", goodbg: soft("good"), warnbg: soft("warn"), badbg: soft("bad"), "acc-soft": soft("acc"), stage: x.dark ? mix(c.bg, "#000000", .5) : mix(c.bg, "#000000", .1), shadow: x.dark ? "0 1px 2px #0006,0 10px 30px #0007" : "0 1px 2px #0b12240f,0 8px 28px #0b122414" };
  }
  function paint() {
    const id = now(), base = get(id), a = S.set.accent, x = okHex(a || "") && !mine(id) ? { ...base, c: { ...base.c, accf: a, acc: readable(a, base) } } : base;
    for (const [k, v] of Object.entries(vars(x))) root.style.setProperty("--" + k, v);
    root.classList.toggle("dark", !!x.dark); root.style.colorScheme = x.dark ? "dark" : "light";
    // Android draws its own bars around the page.
    if (FS.phone?.()) FS.invoke("bars", { color: x.c.bg, dark: !!x.dark }).catch(() => {});
  }
  /** The accent for text on this theme: the same color, moved until it can be read. */
  function readable(a, x) { let c = a; for (let i = 0; i < 12 && contrast(c, x.c.bg) < 4.5; i++) c = mix(c, x.dark ? "#ffffff" : "#000000", .12); return c; }
  /** What is hard to read in a theme, in words. */
  function trouble(x) {
    const c = x.c, l = []; if (contrast(c.ink, c.bg) < 4.5) l.push("Text on the window"); if (contrast(c.mut, c.bg) < 3.5) l.push("Quiet text on the window"); if (contrast(c.ink, c.fill) < 4.5) l.push("Text on buttons"); if (contrast(c.acc, c.bg) < 3) l.push("Links on the window"); if (contrast(c.ink, c.bg2) < 4.5) l.push("Text on the sidebar"); return l;
  }
  /** A theme as one short line people can send to each other. */
  const code = (x) => `fluidstore:${encodeURIComponent(x.n)}:${x.dark ? 1 : 0}:${COLORS.map(([k]) => x.c[k].slice(1)).join("")}`;
  function decode(s) {
    const m = String(s).trim().match(/^fluidstore:([^:]{1,120}):([01]):([0-9a-f]{72})$/i); if (!m) return null; let n; try { n = decodeURIComponent(m[1]).slice(0, 40); } catch { return null; }
    return { n, dark: +m[2], c: Object.fromEntries(COLORS.map(([k], i) => [k, "#" + m[3].slice(i * 6, i * 6 + 6).toLowerCase()])) };
  }
  /** Only well-formed themes are kept, whoever wrote the settings file. */
  const clean = (l) => (Array.isArray(l) ? l : []).filter((x) => x && typeof x.id === "string" && typeof x.n === "string" && x.c && COLORS.every(([k]) => okHex(x.c[k] || ""))).slice(0, 60).map((x) => ({ id: x.id, n: x.n.slice(0, 40), dark: x.dark ? 1 : 0, c: Object.fromEntries(COLORS.map(([k]) => [k, x.c[k]])) }));

  FS.themes = { COLORS, PRESETS, get, mine, now, paint, trouble, code, decode, clean, contrast, okHex, readable };
})();
