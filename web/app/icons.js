// The FluidStore icon (Full bag), drawn as layered SVG on the frame shared by the Fluid apps
// (1024 canvas, 824 body). Original art. Works in the page (window.StoreIcons) and in Node.
// Each concept: make(small) returns { defs, art }; small drops fine detail for 16 to 32 px.
(function (root) {
  const f = (n) => +n.toFixed(2);
  function squircle(x, y, w, r) {
    const R = x + w, B = y + w, k = (n) => f(n * r);
    const c = [[1.52866483, 0], [1.08849323, 0], [0.86840689, 0], [0.631494, 0.074911], [0.372824, 0.169059], [0.169059, 0.372824], [0.074911, 0.631494], [0, 0.868407], [0, 1.088493], [0, 1.52866483]];
    const corner = (m) => { const p = m.map(([a, b]) => `${f(a)} ${f(b)}`); return `L${p[0]} C${p[1]} ${p[2]} ${p[3]} C${p[4]} ${p[5]} ${p[6]} C${p[7]} ${p[8]} ${p[9]}`; };
    const rev = [...c].reverse();
    return `M${f(x + k(1.52866483))} ${y} ` + corner(c.map(([a, b]) => [R - k(a), y + k(b)])) + corner(rev.map(([a, b]) => [R - k(a), B - k(b)])) + corner(c.map(([a, b]) => [x + k(a), B - k(b)])) + corner(rev.map(([a, b]) => [x + k(a), y + k(b)])) + "Z";
  }
  const BODY = squircle(100, 100, 824, 185.4);
  const grad = (id, stops, dir = "0 0 0 1") => { const [x1, y1, x2, y2] = dir.split(" "); return `<linearGradient id="${id}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${stops.map(([o, c, a = 1]) => `<stop offset="${o}" stop-color="${c}"${a < 1 ? ` stop-opacity="${a}"` : ""}/>`).join("")}</linearGradient>`; };
  const rad = (id, stops, cx = .5, cy = .5, r = .5) => `<radialGradient id="${id}" cx="${cx}" cy="${cy}" r="${r}">${stops.map(([o, c, a = 1]) => `<stop offset="${o}" stop-color="${c}"${a < 1 ? ` stop-opacity="${a}"` : ""}/>`).join("")}</radialGradient>`;

  // Shared parts: four candy colors for "apps", used as little tiles in most concepts.
  const APP = [["#6cc4ff", "#1c6fe8"], ["#ffcf5c", "#f39a17"], ["#6ff0b8", "#0fa36b"], ["#ff9a8a", "#e5453f"], ["#c5a8ff", "#7446e6"]];
  const appDefs = APP.map((c, i) => grad("a" + i, [[0, c[0]], [1, c[1]]])).join("") + grad("ah", [[0, "#fff", .85], [.45, "#fff", 0]]);
  const app = (x, y, w, i, s, rot = 0) => `<g${rot ? ` transform="rotate(${rot} ${x + w / 2} ${y + w / 2})"` : ""}><rect x="${x}" y="${y}" width="${w}" height="${w}" rx="${f(w * .26)}" fill="url(#a${i})"/>${s ? "" : `<rect x="${x + 4}" y="${y + 4}" width="${w - 8}" height="${w - 8}" rx="${f(w * .24)}" fill="none" stroke="url(#ah)" stroke-width="7"/>`}</g>`;

  const C = [];
  const add = (id, name, idea, bg, make) => C.push({ id, name, idea, bg, make });

  add("bag", "Full bag", "A shopping bag with your apps poking out of the top.", ["#5aa9ff", "#1546c9"], (s) => ({
    defs: appDefs + grad("b", [[0, "#ffffff"], [1, "#cfdcf3"]]) + grad("bi", [[0, "#8fa6d4"], [1, "#c6d3ec"]]) + grad("h", [[0, "#3d64c4"], [1, "#24449c"]]),
    art: `<g filter="url(#sh)"><path d="M262 420H762L742 470H282Z" fill="url(#bi)"/></g><g filter="url(#sh2)">${app(300, 262, 190, 1, s, -10)}${app(536, 262, 190, 3, s, 9)}${app(414, 214, 200, 2, s)}</g>` +
      `<g filter="url(#sh)"><path d="M250 430H774Q800 430 803 456L826 752Q830 808 774 808H250Q194 808 198 752L221 456Q224 430 250 430Z" fill="url(#b)"/></g>` +
      (s ? "" : `<path d="M250 437H774Q794 437 797 456" fill="none" stroke="#fff" stroke-width="8"/>`) +
      `<path d="M400 520V560A112 112 0 0 0 624 560V520" fill="none" stroke="url(#h)" stroke-width="${s ? 60 : 40}" stroke-linecap="round"/>` }));

  const FILTERS = `<filter id="sh" x="-30%" y="-30%" width="160%" height="170%"><feDropShadow dx="0" dy="20" stdDeviation="20" flood-color="#07122b" flood-opacity=".34"/></filter><filter id="sh2" x="-30%" y="-30%" width="160%" height="170%"><feDropShadow dx="0" dy="8" stdDeviation="9" flood-color="#07122b" flood-opacity=".3"/></filter><filter id="fs" x="-15%" y="-15%" width="130%" height="135%"><feGaussianBlur stdDeviation="14"/></filter>`;
  const BG = { dark: ["#454a57", "#12141a"], light: ["#ffffff", "#d9e0ea"], blue: ["#5aa9ff", "#1546c9"], mint: ["#5eeac0", "#04806c"], sunset: ["#ffb45e", "#e4473a"], grape: ["#a98bff", "#4a27c4"], rose: ["#ff9ec0", "#cf2f6c"] };
  function svg(id, { variant = "default", small = false, size } = {}) {
    const c = C.find((x) => x.id === id) || C[0], bg = BG[variant] || c.bg, m = c.make(small), u = `${id}${variant}${small ? "s" : ""}`;
    const defs = FILTERS + grad("bg", [[0, bg[0]], [1, bg[1]]]) + rad("gl", [[0, "#fff", variant === "dark" ? .16 : .38], [1, "#fff", 0]], .5, 0, .75) + grad("ed", [[0, "#fff", .8], [.35, "#fff", .05], [.8, "#000", 0], [1, "#000", .22]]) + m.defs + `<clipPath id="bd"><path d="${BODY}"/></clipPath>`;
    const art = small ? `<g transform="translate(512 512) scale(1.08) translate(-512 -512)">${m.art}</g>` : m.art;
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${small ? "92 92 840 840" : "60 60 904 904"}"${size ? ` width="${size}" height="${size}"` : ""}><defs>${defs}</defs>${small ? "" : `<path d="${BODY}" transform="translate(0 14)" fill="#000" opacity=".28" filter="url(#fs)"/>`}<g clip-path="url(#bd)"><path d="${BODY}" fill="url(#bg)"/><rect x="100" y="100" width="824" height="620" fill="url(#gl)"/>${art}<path d="${BODY}" fill="none" stroke="url(#ed)" stroke-width="${small ? 20 : 12}"/></g></svg>`
      .replace(/id="([a-z0-9]+)"/gi, `id="${u}-$1"`).replace(/url\(#([a-z0-9]+)\)/gi, `url(#${u}-$1)`);
  }
  /** One layer of an Android icon. The system cuts the shape, so the body fills the visible middle of the canvas. */
  function layer(part, id = "bag") {
    const c = C.find((x) => x.id === id) || C[0], m = c.make(false), defs = FILTERS + grad("bg", [[0, c.bg[0]], [1, c.bg[1]]]) + m.defs;
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-106 -106 1236 1236"><defs>${defs}</defs>${part === "bg" ? `<rect x="-106" y="-106" width="1236" height="1236" fill="url(#bg)"/>` : `<g transform="translate(512 512) scale(.86) translate(-512 -530)">${m.art}</g>`}</svg>`;
  }
  const api = { layer, list: C.map(({ id, name, idea, bg }) => ({ id, name, idea, bg })), svg, squircle, BG };
  if (typeof module !== "undefined" && module.exports) module.exports = api; else root.StoreIcons = api;
})(this);
