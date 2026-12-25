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
put(path.join(out, "32x32.png"), P[32]); put(path.join(out, "128x128.png"), P[128]); put(path.join(out, "128x128@2x.png"), P[256]); put(path.join(out, "icon.png"), P[512]);
put(path.join(root, "docs/images/logo.png"), P[256]);
// A Windows .ico is a small table followed by the PNGs.
const L = [16, 24, 32, 48, 64, 256], h = Buffer.alloc(6 + 16 * L.length); h.writeUInt16LE(1, 2); h.writeUInt16LE(L.length, 4);
let at = h.length; L.forEach((n, i) => { const o = 6 + 16 * i; h[o] = h[o + 1] = n & 255; h.writeUInt16LE(1, o + 4); h.writeUInt16LE(32, o + 6); h.writeUInt32LE(P[n].length, o + 8); h.writeUInt32LE(at, o + 12); at += P[n].length; });
put(path.join(out, "icon.ico"), Buffer.concat([h, ...L.map((n) => P[n])]));
await b.close();
console.log("Icons written.");
