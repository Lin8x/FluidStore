// Draws the icon with Chrome and writes every file the builds need.
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
const root = path.resolve(import.meta.dirname, ".."), require = createRequire(path.join(root, "web/package.json"));
const { chromium } = require("playwright-core");
const ctx = { exports: {} };
new Function("module", fs.readFileSync(path.join(root, "web/app/icons.js"), "utf8"))(ctx);
const I = ctx.exports, out = path.join(root, "apps/desktop/src-tauri/icons"), id = "io.github.lin8x.fluidstore", hi = path.join(out, "linux/hicolor");
const put = (f, d) => { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, d); };
const chrome = process.env.CHROME || ["/usr/bin/google-chrome", "/usr/bin/chromium", "/opt/pw-browsers/chromium"].find((p) => fs.existsSync(p));
const b = await chromium.launch({ executablePath: chrome, args: ["--no-sandbox"] }), p = await b.newPage();
// The bare icon, without the soft shadow around it, fills its square like other apps' icons do.
const svg = (small) => I.svg("bag", { small }).replace(/viewBox="[^"]+"/, `viewBox="${small ? "92 92 840 840" : "72 72 880 880"}"`);
const png = async (n) => { await p.setViewportSize({ width: n, height: n }); await p.setContent(`<style>*{margin:0}svg{display:block;width:${n}px;height:${n}px}</style>${svg(n <= 32)}`); return p.screenshot({ omitBackground: true }); };
const P = {};
for (const n of [16, 22, 24, 32, 48, 64, 96, 128, 256, 512]) { P[n] = await png(n); if (n !== 512) put(path.join(hi, `${n}x${n}/apps/${id}.png`), P[n]); }
put(path.join(hi, `scalable/apps/${id}.svg`), svg(false));
put(path.join(hi, `symbolic/apps/${id}-symbolic.svg`), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16"><path fill="#2e3436" fill-rule="evenodd" d="M6 1h4a1 1 0 0 1 1 1v2h1.500a1 1 0 0 1 1 .9l.900 8.900A1.100 1.100 0 0 1 13.300 15H2.700a1.100 1.100 0 0 1-1.100-1.200l.900-8.900a1 1 0 0 1 1-.9H5V2a1 1 0 0 1 1-1zm-1 6v1a3 3 0 0 0 6 0V7H9.700v1a1.700 1.700 0 0 1-3.400 0V7z"/></svg>\n`);
// Android: a background and a foreground the system cuts into its own shape, and a banner for TVs.
const draw = async (w, h, html) => { await p.setViewportSize({ width: w, height: h }); await p.setContent(`<style>*{margin:0}body{background:none}</style>${html}`); return p.screenshot({ omitBackground: true }); };
const fit = (s, n) => s.replace("<svg ", `<svg width="${n}" height="${n}" style="display:block" `), droid = path.join(out, "android");
for (const [d, k] of [["mdpi", 1], ["hdpi", 1.5], ["xhdpi", 2], ["xxhdpi", 3], ["xxxhdpi", 4]]) {
  for (const [n, part] of [["ic_launcher_background", "bg"], ["ic_launcher_foreground", "art"]]) put(path.join(droid, `mipmap-${d}/${n}.png`), await draw(108 * k, 108 * k, fit(I.layer(part), 108 * k)));
  for (const n of ["ic_launcher", "ic_launcher_round"]) put(path.join(droid, `mipmap-${d}/${n}.png`), await draw(48 * k, 48 * k, fit(svg(false), 48 * k)));
}
for (const n of ["ic_launcher", "ic_launcher_round"]) put(path.join(droid, `mipmap-anydpi-v26/${n}.xml`), `<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n    <background android:drawable="@mipmap/ic_launcher_background" />\n    <foreground android:drawable="@mipmap/ic_launcher_foreground" />\n    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />\n</adaptive-icon>\n`);
put(path.join(droid, "drawable/ic_launcher_monochrome.xml"), `<?xml version="1.0" encoding="utf-8"?>\n<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">\n    <group android:scaleX="3.1" android:scaleY="3.1" android:translateX="29.2" android:translateY="29.2">\n        <path android:fillColor="#fff" android:fillType="evenOdd" android:pathData="M6 1h4a1 1 0 0 1 1 1v2h1.5a1 1 0 0 1 1 .9l.9 8.9A1.1 1.1 0 0 1 13.3 15H2.7a1.1 1.1 0 0 1 -1.1 -1.2l.9 -8.9a1 1 0 0 1 1 -.9H5V2a1 1 0 0 1 1 -1zm-1 6v1a3 3 0 0 0 6 0V7H9.7v1a1.7 1.7 0 0 1 -3.4 0V7z" />\n    </group>\n</vector>\n`);
put(path.join(droid, "drawable-xhdpi/tv_banner.png"), await draw(640, 360, `<div style="width:640px;height:360px;display:flex;align-items:center;justify-content:center;gap:26px;background:linear-gradient(#5aa9ff,#1546c9);font:700 74px system-ui,sans-serif;color:#fff;letter-spacing:-2px">${fit(svg(false), 170)}<span>FluidStore</span></div>`));
put(path.join(out, "32x32.png"), P[32]); put(path.join(out, "128x128.png"), P[128]); put(path.join(out, "128x128@2x.png"), P[256]); put(path.join(out, "icon.png"), P[512]);
put(path.join(root, "docs/images/logo.png"), P[256]);
// A Windows .ico is a small table followed by the PNGs.
const L = [16, 24, 32, 48, 64, 256], h = Buffer.alloc(6 + 16 * L.length); h.writeUInt16LE(1, 2); h.writeUInt16LE(L.length, 4);
let at = h.length; L.forEach((n, i) => { const o = 6 + 16 * i; h[o] = h[o + 1] = n & 255; h.writeUInt16LE(1, o + 4); h.writeUInt16LE(32, o + 6); h.writeUInt32LE(P[n].length, o + 8); h.writeUInt32LE(at, o + 12); at += P[n].length; });
put(path.join(out, "icon.ico"), Buffer.concat([h, ...L.map((n) => P[n])]));
await b.close();
console.log("Icons written.");
