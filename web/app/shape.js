// Gives every app icon the same look: one full square, which the page then rounds like all the others.
// Three kinds come in. A full picture stays as it is. An icon that brings its own plate, such as a circle
// or a rounded square, gets its plate's color carried on into the corners. A loose drawing gets a plate.
"use strict";
window.SHAPE = (() => {
  const N = 64, OUT = 192;
  const canvas = (n) => { const c = document.createElement("canvas"); c.width = c.height = n; return [c, c.getContext("2d", { willReadFrequently: n === N })]; };
  const css = (c) => `rgb(${c.map((v) => Math.max(0, Math.min(255, Math.round(v)))).join()})`;
  /** What kind of icon this is, from its pixels: {kind, box: [x, y, w, h] from 0 to 1, top, bottom}. */
  function look(d) {
    const a = (x, y) => d[(y * N + x) * 4 + 3], px = (x, y) => [0, 1, 2].map((i) => d[(y * N + x) * 4 + i]);
    let x0 = N, y0 = N, x1 = -1, y1 = -1, lx0 = N, ly0 = N, lx1 = -1, ly1 = -1;
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { const v = a(x, y); if (v > 20) { lx0 = Math.min(lx0, x); lx1 = Math.max(lx1, x); ly0 = Math.min(ly0, y); ly1 = Math.max(ly1, y); } if (v > 215) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); } }
    if (lx1 < 0) return null;
    const loose = { kind: "loose", box: [lx0 / N, ly0 / N, (lx1 - lx0 + 1) / N, (ly1 - ly0 + 1) / N] };
    // How light the drawing is, to pick a plate it can be seen on.
    let sum = 0, n = 0, light = 0; for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 128) { const l = (d[i] * .3 + d[i + 1] * .59 + d[i + 2] * .11) / 255; sum += l; n++; if (l > .82) light++; }
    loose.dark = n > 0 && (sum / n > .8 || light / n > .72);
    if (x1 < 0) return loose;
    const w = x1 - x0 + 1, h = y1 - y0 + 1; let solid = 0; for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) if (a(x, y) > 215) solid++;
    const part = solid / (w * h), box = [x0 / N, y0 / N, w / N, h / N], even = Math.min(w, h) / Math.max(w, h) > .93;
    if (part > .995 && even && w > N * .9) return { kind: "full", box };
    if (!even || w < N * .5 || part < .74) return loose;
    // Walk in from all around, and take the color just inside the edge.
    const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, rim = [];
    for (let i = 0; i < 72; i++) { const t = i / 72 * Math.PI * 2, dx = Math.cos(t), dy = Math.sin(t); for (let r = N * .75; r > N * .2; r -= .5) { const x = Math.round(cx + dx * r), y = Math.round(cy + dy * r); if (x < x0 || y < y0 || x > x1 || y > y1 || a(x, y) <= 215) continue; const q = r - 2.5; rim.push([(y - y0) / h, px(Math.round(cx + dx * q), Math.round(cy + dy * q))]); break; } }
    if (rim.length < 60) return loose;
    // A straight line from top to bottom for each color, and how far the rim strays from it.
    const my = rim.reduce((s, r) => s + r[0], 0) / rim.length, vy = rim.reduce((s, r) => s + (r[0] - my) ** 2, 0) || 1, top = [], bottom = []; let off = 0;
    for (const i of [0, 1, 2]) { const m = rim.reduce((s, r) => s + r[1][i], 0) / rim.length, k = rim.reduce((s, r) => s + (r[0] - my) * (r[1][i] - m), 0) / vy; top[i] = m - k * my; bottom[i] = m + k * (1 - my); off += rim.reduce((s, r) => s + (r[1][i] - (top[i] + (bottom[i] - top[i]) * r[0])) ** 2, 0) / rim.length; }
    off = Math.sqrt(off / 3); const square = part > .87;
    return off < (square ? 60 : 30) ? { kind: square ? "square" : "circle", box, top, bottom } : loose;
  }
  /** Any picture in, a finished square out, as a data address. Null when there is nothing in it. */
  function make(img) {
    const iw = img.naturalWidth || 128, ih = img.naturalHeight || 128, m = Math.max(iw, ih), [, s] = canvas(N);
    const put = (c, size, x, y) => c.drawImage(img, x + (m - iw) / 2 / m * size, y + (m - ih) / 2 / m * size, iw / m * size, ih / m * size);
    s.imageSmoothingQuality = "high"; put(s, N, 0, 0); const k = look(s.getImageData(0, 0, N, N).data); if (!k) return null;
    const [c, o] = canvas(OUT), [bx, by, bw, bh] = k.box; o.imageSmoothingQuality = "high";
    const fill = (a, b) => { const l = o.createLinearGradient(0, 0, 0, OUT); l.addColorStop(0, a); l.addColorStop(1, b); o.fillStyle = l; o.fillRect(0, 0, OUT, OUT); };
    // `size` is how big the whole picture gets, so that its visible part is `part` of the square.
    const fit = (part) => { const size = OUT * part / Math.max(bw, bh); put(o, size, OUT / 2 - (bx + bw / 2) * size, OUT / 2 - (by + bh / 2) * size); };
    if (k.kind === "full") { fill("#fff", "#fff"); fit(1); }
    else if (k.kind === "loose") { if (k.dark) fill("#4a5160", "#20242d"); else fill("#ffffff", "#eceff4"); fit(.7); }
    else { fill(css(k.top), css(k.bottom)); o.save(); o.beginPath(); if (k.kind === "circle") o.arc(OUT / 2, OUT / 2, OUT * .488, 0, 7); else o.roundRect(0, 0, OUT, OUT, OUT * .1); o.clip(); fit(k.kind === "circle" ? 1 : 1.05); o.restore(); }
    c.kind = k.kind; return c;
  }
  const load = (src) => new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = no; i.src = src; });
  return { make, icon: async (src) => { const c = make(await load(src)); if (!c) throw new Error("empty"); return c.toDataURL("image/png"); } };
})();
