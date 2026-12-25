// FluidStore app icon concepts, drawn as layered SVG on the frame shared by the Fluid apps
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
  const arrow = (cx, y0, y1, w, head) => `M${cx} ${y0}V${y1}M${cx - head} ${y1 - head}L${cx} ${y1}L${cx + head} ${y1 - head}`;

  const C = [];
  const add = (id, name, idea, bg, make) => C.push({ id, name, idea, bg, make });

  add("bag", "Full bag", "A shopping bag with your apps poking out of the top.", ["#5aa9ff", "#1546c9"], (s) => ({
    defs: appDefs + grad("b", [[0, "#ffffff"], [1, "#cfdcf3"]]) + grad("bi", [[0, "#8fa6d4"], [1, "#c6d3ec"]]) + grad("h", [[0, "#3d64c4"], [1, "#24449c"]]),
    art: `<g filter="url(#sh)"><path d="M262 420H762L742 470H282Z" fill="url(#bi)"/></g><g filter="url(#sh2)">${app(300, 262, 190, 1, s, -10)}${app(536, 262, 190, 3, s, 9)}${app(414, 214, 200, 2, s)}</g>` +
      `<g filter="url(#sh)"><path d="M250 430H774Q800 430 803 456L826 752Q830 808 774 808H250Q194 808 198 752L221 456Q224 430 250 430Z" fill="url(#b)"/></g>` +
      (s ? "" : `<path d="M250 437H774Q794 437 797 456" fill="none" stroke="#fff" stroke-width="8"/>`) +
      `<path d="M400 520V560A112 112 0 0 0 624 560V520" fill="none" stroke="url(#h)" stroke-width="${s ? 60 : 40}" stroke-linecap="round"/>` }));

  add("awning", "Corner shop", "A striped shop awning over a door of apps.", ["#fff4e0", "#f3c98f"], (s) => {
    const n = 5, x0 = 216, w = 592 / n, cols = ["#f2564d", "#ffffff"];
    return { defs: appDefs + grad("wall", [[0, "#ffffff"], [1, "#e3e7ef"]]) + grad("r", [[0, "#ff7c6d"], [1, "#d8322f"]]) + grad("w", [[0, "#ffffff"], [1, "#dfe5ef"]]) + grad("dk", [[0, "#3a4358"], [1, "#1c2233"]]),
      art: `<g filter="url(#sh)"><rect x="252" y="400" width="520" height="396" rx="34" fill="url(#wall)"/></g><rect x="300" y="500" width="424" height="296" rx="24" fill="url(#dk)"/>` +
        (s ? app(340, 560, 150, 0, s) + app(534, 560, 150, 2, s) : app(334, 530, 108, 0, s) + app(458, 530, 108, 1, s) + app(582, 530, 108, 2, s) + app(334, 654, 108, 3, s) + app(458, 654, 108, 4, s) + app(582, 654, 108, 0, s)) +
        `<g filter="url(#sh)">${Array.from({ length: n }, (_, i) => `<path d="M${f(x0 + i * w + (i - n / 2) * -10)} 232H${f(x0 + (i + 1) * w + (i + 1 - n / 2) * -10)}L${f(x0 + (i + 1) * w)} 420V${430}A${w / 2} ${w / 2} 0 0 1 ${f(x0 + i * w)} 430V420Z" fill="url(#${i % 2 ? "w" : "r"})"/>`).join("")}</g>` +
        (s ? "" : `<path d="M244 236H780" stroke="#fff" stroke-opacity=".7" stroke-width="8" stroke-linecap="round"/>`) };
  });

  add("crate", "Open crate", "A wooden crate of apps, straight from the source.", ["#57d6a4", "#0a6f56"], (s) => ({
    defs: appDefs + grad("wd", [[0, "#f2c078"], [1, "#c9822f"]]) + grad("wk", [[0, "#8c5519"], [1, "#6a3c0e"]]) + grad("wp", [[0, "#ffd899"], [1, "#d99440"]]),
    art: `<g filter="url(#sh)"><rect x="232" y="430" width="560" height="340" rx="30" fill="url(#wk)"/></g><g filter="url(#sh2)">${app(276, 300, 200, 0, s, -8)}${app(548, 300, 200, 4, s, 8)}${app(408, 244, 208, 1, s)}</g>` +
      `<g filter="url(#sh)">${[0, 1, 2].slice(0, s ? 2 : 3).map((i) => { const h = s ? 158 : 104, y = 470 + i * (h + 10); return `<rect x="206" y="${y}" width="612" height="${h}" rx="22" fill="url(#wd)"/>${s ? "" : `<rect x="212" y="${y + 5}" width="600" height="7" rx="4" fill="#fff" opacity=".45"/>`}`; }).join("")}</g>` +
      `<g filter="url(#sh2)"><rect x="226" y="456" width="${s ? 90 : 66}" height="354" rx="18" fill="url(#wp)"/><rect x="${s ? 708 : 732}" y="456" width="${s ? 90 : 66}" height="354" rx="18" fill="url(#wp)"/></g>` +
      (s ? "" : [500, 630, 760].map((y) => `<circle cx="259" cy="${y}" r="9" fill="#7a4814"/><circle cx="765" cy="${y}" r="9" fill="#7a4814"/>`).join("")) }));

  add("tiles", "Drop in", "Three apps, and the one you're about to get.", ["#ffffff", "#d9e2f0"], (s) => {
    const w = s ? 270 : 250, g = s ? 34 : 30, x = 512 - w - g / 2, y = 512 - w - g / 2, X = x + w + g, Y = y + w + g, c = X + w / 2, d = Y + w / 2;
    return { defs: appDefs + grad("gb", [[0, "#3d4660"], [1, "#171c2b"]]),
      art: `<g filter="url(#sh)">${app(x, y, w, 0, s)}${app(X, y, w, 1, s)}${app(x, Y, w, 2, s)}</g><g filter="url(#sh)"><rect x="${X}" y="${Y}" width="${w}" height="${w}" rx="${w * .26}" fill="url(#gb)"/></g>` +
        `<path d="${arrow(c, d - 66, d + 58, 0, 56)}" fill="none" stroke="#fff" stroke-width="${s ? 46 : 34}" stroke-linecap="round" stroke-linejoin="round"/>` };
  });

  add("shelf", "Stocked shelves", "Rows of apps on glass shelves, lit from above.", ["#7d6bff", "#3015a8"], (s) => {
    const rows = s ? [[0, 1], [3, 2]] : [[0, 1, 2], [3, 4, 0]], w = s ? 214 : 158;
    return { defs: appDefs + grad("sf", [[0, "#ffffff", .95], [1, "#b8b4ff", .8]]) + grad("cb", [[0, "#ffffff", .22], [1, "#ffffff", .06]]) + rad("lt", [[0, "#fff", .5], [1, "#fff", 0]]),
      art: `<rect x="212" y="220" width="600" height="584" rx="70" fill="url(#cb)" stroke="#fff" stroke-opacity=".35" stroke-width="8"/>${s ? "" : `<ellipse cx="512" cy="300" rx="280" ry="120" fill="url(#lt)"/>`}` +
        rows.map((r, j) => { const y = j ? 736 : 480, tw = r.length * w + (r.length - 1) * 26; return `<g filter="url(#sh2)">${r.map((k, i) => app(512 - tw / 2 + i * (w + 26), y - w, w, (k + j) % 5, s)).join("")}</g><g filter="url(#sh)"><rect x="190" y="${y}" width="644" height="${s ? 40 : 28}" rx="14" fill="url(#sf)"/></g>`; }).join("") };
  });

  add("tray", "Landing tray", "A solid download arrow dropping into a tray.", ["#3b4256", "#0f131e"], (s) => ({
    defs: appDefs + grad("ar", [[0, "#ffe07a"], [1, "#f58a12"]]) + grad("tr", [[0, "#ffffff"], [1, "#b9c4d8"]]) + grad("ti", [[0, "#2a3042"], [1, "#4a536b"]]),
    art: `<g filter="url(#sh)"><path d="M206 560H330Q352 560 360 582L372 612Q382 636 408 636H616Q642 636 652 612L664 582Q672 560 694 560H818V740Q818 806 752 806H272Q206 806 206 740Z" fill="url(#tr)"/></g>${s ? "" : `<path d="M214 566H330Q350 566 358 584L370 614Q380 642 408 642H616Q644 642 654 614L666 584Q674 566 694 566H810" fill="none" stroke="#fff" stroke-width="8"/>`}` +
      `<g filter="url(#sh)"><path d="M438 238Q438 212 464 212H560Q586 212 586 238V392H672Q706 392 684 420L536 582Q512 608 488 582L340 420Q318 392 352 392H438Z" fill="url(#ar)"/></g>${s ? "" : `<path d="M448 392V242Q448 222 468 222H556" fill="none" stroke="#fff" stroke-opacity=".75" stroke-width="9" stroke-linecap="round"/>`}` }));

  add("parcel", "Parcel", "A taped cardboard parcel with an app for a label.", ["#8ed0ff", "#2b7de0"], (s) => ({
    defs: appDefs + grad("k1", [[0, "#f0c48b"], [1, "#d59a55"]]) + grad("k2", [[0, "#ffdfb0"], [1, "#efbf80"]]) + grad("tp", [[0, "#ffffff", .85], [1, "#ffffff", .55]]),
    art: `<g filter="url(#sh)"><path d="M282 246H742Q764 246 774 266L826 392H198L250 266Q260 246 282 246Z" fill="url(#k2)"/><path d="M198 384H826V744Q826 800 770 800H254Q198 800 198 744Z" fill="url(#k1)"/></g>${s ? "" : `<path d="M204 392H820" stroke="#a86f2d" stroke-opacity=".5" stroke-width="6"/>`}` +
      `<path d="M466 246H558L572 392V${s ? 470 : 480}H452V392Z" fill="url(#tp)"/><g filter="url(#sh2)">${app(s ? 382 : 404, s ? 510 : 530, s ? 260 : 216, 0, s)}</g><path d="${s ? arrow(512, 576, 694, 0, 54) : arrow(512, 584, 690, 0, 46)}" fill="none" stroke="#fff" stroke-width="${s ? 44 : 30}" stroke-linecap="round" stroke-linejoin="round"/>` }));

  add("rocket", "Launch pad", "A little rocket, for a store that also launches your apps.", ["#ff9f6b", "#d8325c"], (s) => ({
    defs: grad("ro", [[0, "#ffffff"], [.5, "#f0f3fa"], [1, "#b8c3d8"]], "0 0 1 0") + grad("fi", [[0, "#5d6cff"], [1, "#2a2fae"]]) + grad("nz", [[0, "#ff8d7c"], [1, "#d92f38"]]) + rad("wi", [[0, "#aee6ff"], [1, "#1d6fd8"]], .4, .3, .8) + grad("fl", [[0, "#fff3b0"], [.5, "#ffc23d"], [1, "#ff7a1a"]]),
    art: `<g transform="rotate(38 512 512)"><path d="M458 728Q512 900 566 728Z" fill="url(#fl)" filter="url(#sh2)"/><g filter="url(#sh)"><path d="M402 520L304 640Q290 660 296 690L306 744L420 680ZM622 520L720 640Q734 660 728 690L718 744L604 680Z" fill="url(#fi)"/><path d="M512 172Q650 300 650 500Q650 640 602 740H422Q374 640 374 500Q374 300 512 172Z" fill="url(#ro)"/><path d="M512 172Q594 248 628 352H396Q430 248 512 172Z" fill="url(#nz)"/></g>` +
      `<circle cx="512" cy="474" r="${s ? 82 : 70}" fill="#3a4567"/><circle cx="512" cy="474" r="${s ? 60 : 52}" fill="url(#wi)"/>${s ? "" : `<path d="M478 456Q486 436 508 432" fill="none" stroke="#fff" stroke-width="10" stroke-linecap="round"/><path d="M422 700H602" stroke="#8e9bb8" stroke-width="10"/>`}</g>` }));

  add("toolbox", "Toolbox", "A red toolbox: install, update and fix everything.", ["#ffe49a", "#f0a818"], (s) => ({
    defs: grad("tb", [[0, "#ff7466"], [1, "#c9262c"]]) + grad("tl", [[0, "#ff9384"], [1, "#e0403c"]]) + grad("mt", [[0, "#ffffff"], [.5, "#cfd6e2"], [1, "#8b96aa"]]) + grad("hd", [[0, "#4a5268"], [1, "#1d2231"]]),
    art: `<path d="M388 372V316Q388 246 458 246H566Q636 246 636 316V372" fill="none" stroke="url(#hd)" stroke-width="${s ? 76 : 56}" filter="url(#sh2)"/><g filter="url(#sh)"><rect x="196" y="350" width="632" height="430" rx="62" fill="url(#tb)"/></g><path d="M196 412Q196 350 258 350H766Q828 350 828 412V536H196Z" fill="url(#tl)"/>${s ? "" : `<path d="M208 408Q212 360 260 360H764Q812 360 816 408" fill="none" stroke="#fff" stroke-opacity=".7" stroke-width="9"/>`}` +
      `<rect x="196" y="528" width="632" height="16" fill="#8f1520" opacity=".5"/><g filter="url(#sh2)"><rect x="${s ? 430 : 446}" y="${s ? 462 : 480}" width="${s ? 164 : 132}" height="${s ? 148 : 116}" rx="26" fill="url(#mt)"/>${s ? "" : `<rect x="272" y="496" width="62" height="84" rx="16" fill="url(#mt)"/><rect x="690" y="496" width="62" height="84" rx="16" fill="url(#mt)"/>`}</g>` }));

  add("plug", "Every socket", "One plug that fits any source.", ["#4be0c4", "#04756f"], (s) => ({
    defs: appDefs + grad("pl", [[0, "#ffffff"], [1, "#c9d6e6"]]) + grad("pr", [[0, "#ffe9a3"], [.5, "#f3b32c"], [1, "#b86f0c"]]) + grad("cd", [[0, "#dfe8f3"], [1, "#94a6bd"]]),
    art: `<path d="M512 640V850" stroke="url(#cd)" stroke-width="${s ? 90 : 64}" stroke-linecap="butt"/><path d="M512 640V930" stroke="#c0cedf" stroke-width="${s ? 90 : 64}"/><g filter="url(#sh2)"><rect x="384" y="196" width="${s ? 78 : 62}" height="230" rx="28" fill="url(#pr)"/><rect x="${s ? 562 : 578}" y="196" width="${s ? 78 : 62}" height="230" rx="28" fill="url(#pr)"/></g>` +
      `<g filter="url(#sh)"><path d="M316 386H708Q742 386 742 420V500Q742 700 580 706H444Q282 700 282 500V420Q282 386 316 386Z" fill="url(#pl)"/></g>${s ? "" : `<path d="M318 394H706Q732 394 734 420" fill="none" stroke="#fff" stroke-width="8"/>`}<g>${s ? app(412, 446, 200, 0, s) : app(372, 440, 88, 0, s) + app(468, 440, 88, 1, s) + app(564, 440, 88, 3, s) + app(420, 540, 88, 2, s) + app(516, 540, 88, 4, s)}</g>` }));

  add("gem", "Hand-picked", "A shop tag with a star, for the best free apps.", ["#ff8fb4", "#b81e62"], (s) => ({
    defs: grad("tg", [[0, "#ffffff"], [1, "#ffd9e6"]]) + grad("st", [[0, "#ffe27a"], [1, "#f29312"]]) + grad("rg", [[0, "#fff3c6"], [.5, "#f2bd48"], [1, "#a9650a"]]),
    art: `<g transform="rotate(-12 512 540)"><g filter="url(#sh)"><path d="M470 250Q512 214 554 250L730 404Q752 424 752 454V764Q752 820 696 820H328Q272 820 272 764V454Q272 424 294 404Z" fill="url(#tg)"/></g><circle cx="512" cy="${s ? 358 : 350}" r="${s ? 50 : 42}" fill="#b81e62"/><circle cx="512" cy="${s ? 358 : 350}" r="${s ? 50 : 42}" fill="none" stroke="url(#rg)" stroke-width="16"/>` +
      `<g filter="url(#sh2)"><path d="${star(512, 612, s ? 176 : 150, s ? 82 : 70)}" fill="url(#st)" stroke="url(#st)" stroke-width="34" stroke-linejoin="round"/></g>${s ? "" : `<path d="M466 560L512 476L552 552" fill="none" stroke="#fff" stroke-opacity=".7" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"/>`}</g>` }));
  function star(cx, cy, R, r) { return "M" + Array.from({ length: 10 }, (_, i) => { const a = (i * 36 - 90) * Math.PI / 180, q = i % 2 ? r : R; return `${f(cx + q * Math.cos(a))} ${f(cy + q * Math.sin(a))}`; }).join("L") + "Z"; }

  add("blocks", "Building blocks", "Snap-together bricks: mix any source you like.", ["#2f3d63", "#0d1430"], (s) => {
    const br = (x, y, w, i, n) => `<g filter="url(#sh2)">${Array.from({ length: n }, (_, k) => `<rect x="${f(x + (w / n) * k + w / n / 2 - 40)}" y="${y - 34}" width="80" height="60" rx="16" fill="url(#a${i})"/>${s ? "" : `<rect x="${f(x + (w / n) * k + w / n / 2 - 32)}" y="${y - 29}" width="64" height="8" rx="4" fill="#fff" opacity=".6"/>`}`).join("")}<rect x="${x}" y="${y}" width="${w}" height="164" rx="26" fill="url(#a${i})"/>${s ? "" : `<rect x="${x + 6}" y="${y + 6}" width="${w - 12}" height="152" rx="22" fill="none" stroke="url(#ah)" stroke-width="8"/>`}</g>`;
    return { defs: appDefs, art: `<g filter="url(#sh)">${br(216, 626, 290, 0, 2)}${br(518, 626, 290, 2, 2)}${br(300, 452, 424, 1, 3)}${br(366, 278, 292, 3, 2)}</g>` };
  });

  const FILTERS = `<filter id="sh" x="-30%" y="-30%" width="160%" height="170%"><feDropShadow dx="0" dy="20" stdDeviation="20" flood-color="#07122b" flood-opacity=".34"/></filter><filter id="sh2" x="-30%" y="-30%" width="160%" height="170%"><feDropShadow dx="0" dy="8" stdDeviation="9" flood-color="#07122b" flood-opacity=".3"/></filter><filter id="fs" x="-15%" y="-15%" width="130%" height="135%"><feGaussianBlur stdDeviation="14"/></filter>`;
  const BG = { dark: ["#454a57", "#12141a"], light: ["#ffffff", "#d9e0ea"], blue: ["#5aa9ff", "#1546c9"], mint: ["#5eeac0", "#04806c"], sunset: ["#ffb45e", "#e4473a"], grape: ["#a98bff", "#4a27c4"], rose: ["#ff9ec0", "#cf2f6c"] };
  function svg(id, { variant = "default", small = false, size } = {}) {
    const c = C.find((x) => x.id === id) || C[0], bg = BG[variant] || c.bg, m = c.make(small), u = `${id}${variant}${small ? "s" : ""}`;
    const defs = FILTERS + grad("bg", [[0, bg[0]], [1, bg[1]]]) + rad("gl", [[0, "#fff", variant === "dark" ? .16 : .38], [1, "#fff", 0]], .5, 0, .75) + grad("ed", [[0, "#fff", .8], [.35, "#fff", .05], [.8, "#000", 0], [1, "#000", .22]]) + m.defs + `<clipPath id="bd"><path d="${BODY}"/></clipPath>`;
    const art = small ? `<g transform="translate(512 512) scale(1.08) translate(-512 -512)">${m.art}</g>` : m.art;
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${small ? "92 92 840 840" : "60 60 904 904"}"${size ? ` width="${size}" height="${size}"` : ""}><defs>${defs}</defs>${small ? "" : `<path d="${BODY}" transform="translate(0 14)" fill="#000" opacity=".28" filter="url(#fs)"/>`}<g clip-path="url(#bd)"><path d="${BODY}" fill="url(#bg)"/><rect x="100" y="100" width="824" height="620" fill="url(#gl)"/>${art}<path d="${BODY}" fill="none" stroke="url(#ed)" stroke-width="${small ? 20 : 12}"/></g></svg>`
      .replace(/id="([a-z0-9]+)"/gi, `id="${u}-$1"`).replace(/url\(#([a-z0-9]+)\)/gi, `url(#${u}-$1)`);
  }
  const api = { list: C.map(({ id, name, idea, bg }) => ({ id, name, idea, bg })), svg, squircle, BG };
  if (typeof module !== "undefined" && module.exports) module.exports = api; else root.StoreIcons = api;
})(this);
