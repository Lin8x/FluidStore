// Uses the real app on an emulator: node web/tests/phone.mjs FluidStore.apk. Pictures go to test-results/.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import { _android } from "playwright-core";
const ID = "io.github.lin8x.fluidstore", apk = process.argv[2], sh = (...a) => execFileSync("adb", a, { encoding: "utf8", maxBuffer: 64 << 20 }), wait = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync("test-results", { recursive: true });
const shot = (n) => fs.writeFileSync(`test-results/${n}.png`, execFileSync("adb", ["exec-out", "screencap", "-p"], { maxBuffer: 64 << 20 }));
const ok = (n) => console.log("ok   " + n), has = (p) => sh("shell", "pm", "list", "packages", p).split(/\s+/).includes("package:" + p);
const until = async (what, f, s = 60) => { const end = Date.now() + s * 1000; for (;;) { let v; try { v = await f(); } catch { /* not yet */ } if (v) return v; if (Date.now() > end) { shot("failed"); throw new Error("Waited too long: " + what); } await wait(700); } };
/** What Android shows. When the emulator's own home screen hangs, its message covers everything, so that goes first. */
const tap = (m) => m && (sh("shell", "input", "tap", String((+m[1] + +m[3]) / 2 | 0), String((+m[2] + +m[4]) / 2 | 0)), true);
const find = (xml, words) => xml.match(new RegExp(`text="(?:${words})"[^>]*?bounds="\\[(\\d+),(\\d+)\\]\\[(\\d+),(\\d+)\\]"`, "i"));
const seen = () => { sh("shell", "uiautomator", "dump", "/sdcard/w.xml"); const x = sh("shell", "cat", "/sdcard/w.xml"); if (/isn't responding/.test(x) && !/FluidStore isn't responding/.test(x)) { console.log("the emulator's home screen hung"); tap(find(x, "Wait")); return ""; } return x; };
/** Presses a button in one of Android's own windows. */
const press = (words, s = 60) => until("Android's button " + words, () => tap(find(seen(), words)), s);
// Whatever hangs, there is always a picture and a log to look at.
const giveUp = (why) => { console.log("FAIL", why); try { shot("failed"); fs.writeFileSync("test-results/logcat.txt", sh("logcat", "-d", "-t", "4000")); } catch { /* the emulator is gone */ } process.exit(1); };
setTimeout(() => giveUp("it took longer than 9 minutes"), 54e4);
try {
  // The emulator's own home screen sometimes freezes, and its message covers everything. FluidStore freezing still counts, see the end.
  sh("shell", "settings", "put", "global", "hide_error_dialogs", "1"); sh("install", "-r", apk); sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1");
 // Android 10 comes with a WebView that is too old, so there is only one thing to check.
  if (+sh("shell", "getprop", "ro.build.version.sdk") < 30) { await until("a word about the old WebView", () => { sh("shell", "uiautomator", "dump", "/sdcard/w.xml"); return sh("shell", "cat", "/sdcard/w.xml").includes("One update first"); }); await wait(800); shot("1-old"); ok("an old WebView gets a clear message, not a white screen"); process.exit(0); }
  const [device] = await _android.devices(), view = await device.webView({ pkg: ID }), S = (f, a) => p.evaluate(f, a); let p = await view.page();
  p.on("pageerror", (e) => console.log("page error:", e.message));
  await until("the first run", () => S(() => FS.S.about.os === "android" && FS.S.first && FS.S.fluid)); await wait(2500); shot("1-welcome"); ok("it starts");
  await S(() => FS.A.wiz(1)); await wait(1500); shot("2-stores"); await S(() => FS.A.wizdone()); await wait(1200); shot("3-today-empty");
  await S(() => { FS.A.droidlist(); }); await until("the list of apps", () => S(() => FS.S.droid.groups.length && !Object.keys(FS.S.jobs).length), 300); ok("it reads the catalogs: " + await S(() => FS.S.droid.apps) + " apps");
  await until("Today", () => S(() => FS.S.lists.trending?.l.length > 5 && FS.S.pick)); await wait(1500); shot("4-today"); await S(() => FS.A.tab("apps")); await wait(1500); shot("5-apps"); await S(() => FS.A.tab("games")); await until("the games", () => S(() => document.querySelectorAll(".main .arow").length > 20)); shot("6-games");
  const app = "com.simplemobiletools.flashlight", id = await S((want) => { const l = Object.values(FS.REG).flatMap((c) => c.from).filter((x) => FS.droid(x.source)); return l.find((x) => x.id === want)?.id || ""; }, app);
  // A small app that hardly changes. Any small one will do if it is gone.
  const pick = id || await S(async () => { const r = await FS.call("search", { q: "flashlight", only: ["fdroid"] }); const c = r.results[0]; FS.card(c); return c.from[0].id; });
  const key = await S((x) => Object.values(FS.REG).find((c) => c.from.some((q) => q.id === x)).key, pick); console.log("installing", pick);
  await S((k) => { FS.S.set.ask = false; FS.A.app(k); FS.A.get(k); }, key); 
  // The way a person does it: the question, Android's switch, and back. The install then goes on by itself.
  const appop = () => sh("shell", "appops", "get", ID, "REQUEST_INSTALL_PACKAGES").trim().replace(/\s+/g, " "), jobs = () => S(() => Object.keys(FS.S.jobs).length);
  await until("the question about the switch", () => S(() => !!document.querySelector('[data-a="permitgo"]'))); await wait(700); shot("7-question"); ok("it asks for the switch first");
  await S(() => { FS.A.permitgo(); }); await press("Allow from this source"); await wait(900); shot("7-switch"); console.log("switch:", appop());
  // Some versions of Android close the app when the switch changes. Then the page is a new one.
  if (!sh("shell", "pidof", ID).trim()) throw new Error("Android closed FluidStore when the switch changed");
  sh("shell", "input", "keyevent", "BACK"); console.log("Android says:", await S(() => FS.call("may_install")));
  await until("Android's question", () => /text="(Install|Update)"/i.test(seen())); ok("it goes on by itself after the switch"); shot("7-android-asks");
  await S(() => { FS.A.stop(Object.keys(FS.S.jobs)[0]); }); await until("cancel", async () => !(await jobs()), 10); ok("cancel works while Android asks"); sh("shell", "input", "keyevent", "BACK"); await wait(1500); if (has(pick)) throw new Error("It was installed after cancel");
  await S((k) => { FS.A.root("apps"); FS.A.app(k); FS.A.get(k); }, key); await press("Install|Update"); await until("the app", () => has(pick)); ok("it installs an app, without asking for the switch again"); await until("Open", () => S((k) => FS.own(FS.REG[k])?.opens, key)); await wait(800); shot("7-app");
  await S((k) => FS.A.open(FS.keyOf(FS.own(FS.REG[k]))), key); await until("the opened app", () => sh("shell", "dumpsys", "activity", "activities").includes(pick + "/")); await wait(1500); shot("8-opened"); ok("it opens it"); sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1"); await wait(1500);
  await S((k) => { FS.A.remove(FS.keyOf(FS.own(FS.REG[k]))); }, key); await press("OK|Uninstall"); await until("it to go", () => !has(pick)); ok("it removes it");
  // A web app: FluidStore makes an app for it, Android installs it, it opens in a window without tabs, and stays open behind others.
  const SITE = "https://en.wikipedia.org/", site = "web:" + SITE, top = () => sh("shell", "dumpsys", "activity", "activities").match(/topResumedActivity=.*/)?.[0] || "", browser = await S(() => FS.S.about.browser); console.log("browser:", browser);
  try { sh("shell", "echo '_ --disable-fre --no-default-browser-check --no-first-run' > /data/local/tmp/chrome-command-line"); sh("shell", "am", "set-debug-app", "--persistent", "com.android.chrome"); } catch { /* there is no Chrome here */ }
  await S((u) => { FS.A.root("web"); FS.A.tab("web"); FS.A.sheet("addweb"); document.querySelector("#wu").value = u; document.querySelector("#wn").value = "Wikipedia"; FS.A.webgo(); }, SITE); await press("Install"); await until("the web app", () => S((k) => FS.S.instMap[k], site)); await wait(1000); shot("8-web-added");
  const web = sh("shell", "pm", "list", "packages", "fluidstore.web").match(/package:(\S+)/)?.[1]; if (!web) throw new Error("Android has no app for it"); if (await S(() => FS.S.inst.filter((x) => /wikipedia/i.test(x.name)).length) !== 1) throw new Error("It is listed more than once"); ok("a web app is an app of its own: " + web);
  /** Starts it the way its icon does, without FluidStore. */
  const icon = () => sh("shell", "monkey", "-p", web, "-c", "android.intent.category.LAUNCHER", "1"), task = () => sh("shell", "dumpsys", "activity", "activities").match(/Task\{[^\n]*/g)?.find((x) => x.includes(web)) || "";
  await S((k) => { FS.A.open(k); }, site); await until("the site", () => /chrome|browser/i.test(top())); await wait(5000); shot("8-web-open"); ok("it opens: " + top().replace(/.* u0 /, "")); console.log("its own place in the recent apps:", task());
  if (browser === "Chrome") { if (!/CustomTab/.test(top())) throw new Error("It opened as a normal page"); if (!task()) throw new Error("It has no place of its own in the recent apps"); sh("shell", "input", "keyevent", "KEYCODE_APP_SWITCH"); await wait(2500); shot("8-web-recent"); sh("shell", "input", "keyevent", "HOME"); await wait(1200); sh("shell", "am", "force-stop", ID); await wait(800); icon(); await until("the same window", () => /CustomTab/.test(top())); await wait(2500); const n = sh("shell", "dumpsys", "activity", "activities").match(/\* Hist .*CustomTabActivity/g)?.length; if (n !== 1) throw new Error("There are " + n + " windows of it"); const away = () => top() && !/CustomTab|fluidstore\.site/.test(top()); sh("shell", "input", "keyevent", "BACK"); await wait(1500); if (!away()) { console.log("the first back closed a tip from Chrome"); sh("shell", "input", "keyevent", "BACK"); } await until("back to close the web app", away, 12); ok("it opens without FluidStore, comes back as it was, and back closes it"); icon(); await wait(350); shot("8-web-start"); await until("it to open again", () => /CustomTab/.test(top())); ok("and it opens again"); }
  sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1"); await wait(1500); await fresh(); await until("the list", () => S((k) => FS.S.instMap[k], site)); await S((k) => { FS.A.remove(k); }, site); await press("OK|Uninstall"); await until("it to go", async () => !has(web) && await S((k) => !FS.S.instMap[k], site)); ok("and it can be removed");
  await S(() => FS.A.root("library")); await wait(1200); shot("9-library");
  { const id = await S(() => FS.S.inst.find((x) => /^com\.android\.(settings|contacts|dialer|camera2|deskclock)$/.test(x.id) || /camera|contacts/i.test(x.id) && x.opens)?.id), r = await S((id) => FS.call("reach", { source: "android", id, here: true }), id); console.log(id, JSON.stringify(r).slice(0, 700)); if (r.box !== "android" || !Object.values(r.perms).some((x) => x[0] === "yes") || !/^[0-9A-F:]{95}$/.test(Object.fromEntries(r.from)["Signing key (SHA-256)"])) throw new Error("Android's permissions can't be read"); await S((id) => { FS.A.root("installed"); FS.A.reach("android:" + id); }, id); await wait(1500); shot("9-security"); ok("it says what an app can reach");
    await S(() => FS.A.root("permissions")); await until("every app's permissions", () => S(() => !!FS.S.reaches)); await wait(800); shot("9-permissions"); const t = await S(async () => { const a = performance.now(); await FS.call("android", {}); return performance.now() - a | 0; }); console.log("the first page of apps takes", t, "ms"); }
  await S(() => FS.A.root("installed")); await wait(2500); shot("9-installed"); await S(() => FS.A.gosec("look")); await wait(1000); shot("10-colors"); await S(() => FS.A.theme("paper")); await wait(1200); shot("11-paper");
  // Back, with the button and with the gesture from the edge. The app was left and opened again before this, which used to break it.
  const front = () => /topResumedActivity=.*fluidstore/i.test(sh("shell", "dumpsys", "activity", "activities")), at = () => S(() => [FS.S.sheet ? "sheet" : "", FS.S.stack[FS.S.stack.length - 1].v, FS.S.sec && FS.S.stack[FS.S.stack.length - 1].v === "settings" ? FS.S.sec : "", FS.S.f.g || ""].filter(Boolean).join(" ")), size = sh("shell", "wm", "size").match(/(\d+)x(\d+)/).slice(1).map(Number);
  const ways = { button: () => sh("shell", "input", "keyevent", "BACK"), gesture: () => sh("shell", "input", "swipe", "2", String(size[1] / 2 | 0), String(size[0] * .6 | 0), String(size[1] / 2 | 0), "180") };
  // Android may make the window again, with a new page in it. From then on that one counts. The page must also stay below the status bar.
  const visible = () => until("the page on screen", async () => { for (const q of p.context().pages().reverse()) if (await q.evaluate(() => document.visibilityState === "visible" && typeof FS === "object" && !!FS.S.fluid).catch(() => false)) { if (q !== p) console.log("the window was made again"); p = q; return true; } });
  const clear = async () => { const h = await S(() => innerHeight * devicePixelRatio); if (h > size[1] - 60) throw new Error(`The page is ${h | 0} of ${size[1]} high, so it is under the status bar`); };
  await S(() => FS.A.root("library")); const small = await S(() => getComputedStyle(document.querySelector("h1")).fontSize); sh("shell", "settings", "put", "system", "font_scale", "1.3"); await wait(2500); await visible(); shot("13-big-text"); if (await at() !== "library") throw new Error("Another font size loses the place: " + await at()); console.log("text:", small, await S(() => getComputedStyle(document.querySelector("h1")).fontSize)); await clear(); ok("another font size keeps the place"); sh("shell", "settings", "put", "system", "font_scale", "1.0"); await wait(1500);
  for (const [how, back] of Object.entries(ways)) {
    if (how === "gesture") { sh("shell", "cmd", "overlay", "enable-exclusive", "--category", "com.android.internal.systemui.navbar.gestural"); await wait(4000); await visible(); await clear(); shot("14-gestures"); if (p.context().pages().length > 1) throw new Error("The old page still runs"); await until("the apps", () => S(async (k) => { if (!FS.REG[k]) (await FS.call("search", { q: "flashlight", only: ["fdroid"] })).results.forEach(FS.card); return !!FS.REG[k]; }, key)); }
    for (const again of [false, true]) {
      if (again) { sh("shell", "input", "keyevent", "HOME"); await wait(1200); sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1"); await wait(1800); }
      await S((k) => { FS.A.tab("apps"); FS.A.dg("Games"); FS.A.app(k); FS.A.sheet("order"); }, key); await wait(700); const seen = [await at()];
      for (let n = 0; n < 4; n++) { back(); await wait(900); if (!front()) throw new Error(`Back by ${how} left the app after ${seen.join(" > ")}`); seen.push(await at()); }
      if (seen.join(" > ") !== "sheet app > app > apps Games > apps > today") throw new Error(`Back by ${how} went ${seen.join(" > ")}`);
      back(); await wait(1200); if (front()) throw new Error(`Back by ${how} on the first page stays in the app`);
      sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1"); await wait(1800); ok(`back by ${how}${again ? ", after coming back to the app" : ""}: ${seen.join(" > ")} > out`);
    }
  }
  sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1"); await wait(1500); await S(() => FS.A.root("fluid")); console.log("Fluid apps:", JSON.stringify(await S(() => FS.S.fluid?.map((x) => [x.id, !!x.can])))); await until("the Fluid apps", () => S(() => FS.S.fluid?.some((x) => x.can) || !!FS.S.fluidWhy)); console.log("why:", await S(() => FS.S.fluidWhy)); await wait(800); shot("12-fluid"); ok("the Fluid apps have files for phones: " + await S(() => FS.S.fluid.filter((x) => x.can).length));
  if (sh("logcat", "-d").includes("ANR in " + ID)) throw new Error("FluidStore froze");
  const mine = await S(() => FS.S.inst.filter((x) => x.type === "app").length); if (!mine) throw new Error("No apps in the list"); ok("it lists apps: " + mine); fs.writeFileSync("test-results/log.txt", await S(() => FS.call("log"))); process.exit(0);
} catch (e) { giveUp(e.message); }
