// Uses the real app on an emulator: node web/tests/phone.mjs FluidStore.apk. Pictures go to test-results/.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import { _android } from "playwright-core";
const ID = "io.github.lin8x.fluidstore", apk = process.argv[2], sh = (...a) => execFileSync("adb", a, { encoding: "utf8", maxBuffer: 64 << 20 }), wait = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync("test-results", { recursive: true });
const shot = (n) => fs.writeFileSync(`test-results/${n}.png`, execFileSync("adb", ["exec-out", "screencap", "-p"], { maxBuffer: 64 << 20 }));
const ok = (n) => console.log("ok   " + n), has = (p) => sh("shell", "pm", "list", "packages", p).split(/\s+/).includes("package:" + p);
const until = async (what, f, s = 60) => { const end = Date.now() + s * 1000; for (;;) { let v; try { v = await f(); } catch { /* not yet */ } if (v) return v; if (Date.now() > end) { shot("failed"); throw new Error("Waited too long: " + what); } await wait(700); } };
/** Presses a button in one of Android's own windows. */
const press = (words, s = 40) => until("Android's button " + words, () => { sh("shell", "uiautomator", "dump", "/sdcard/w.xml"); const m = sh("shell", "cat", "/sdcard/w.xml").match(new RegExp(`text="(?:${words})"[^>]*?bounds="\\[(\\d+),(\\d+)\\]\\[(\\d+),(\\d+)\\]"`, "i")); if (!m) return false; sh("shell", "input", "tap", String((+m[1] + +m[3]) / 2 | 0), String((+m[2] + +m[4]) / 2 | 0)); return true; }, s);
try {
  sh("install", "-r", apk); sh("shell", "appops", "set", ID, "REQUEST_INSTALL_PACKAGES", "allow"); sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1");
  const [device] = await _android.devices(), view = await device.webView({ pkg: ID }), p = await view.page(), S = (f, a) => p.evaluate(f, a);
  p.on("pageerror", (e) => console.log("page error:", e.message));
  await until("the first run", () => S(() => FS.S.about.os === "android" && FS.S.first && FS.S.fluid)); await wait(2500); shot("1-welcome"); ok("it starts");
  await S(() => FS.A.wiz(1)); await wait(1500); shot("2-stores"); await S(() => FS.A.wizdone()); await wait(1200); shot("3-today-empty");
  await S(() => { FS.A.droidlist(); }); await until("the list of apps", () => S(() => FS.S.droid.groups.length && !Object.keys(FS.S.jobs).length), 300); ok("it reads the catalogs: " + await S(() => FS.S.droid.apps) + " apps");
  await until("Today", () => S(() => FS.S.lists.trending?.l.length > 5 && FS.S.pick)); await wait(1500); shot("4-today"); await S(() => FS.A.tab("apps")); await wait(1500); shot("5-apps"); await S(() => FS.A.tab("games")); await until("the games", () => S(() => document.querySelectorAll(".main .arow").length > 20)); shot("6-games");
  const app = "com.simplemobiletools.flashlight", id = await S((want) => { const l = Object.values(FS.REG).flatMap((c) => c.from).filter((x) => FS.droid(x.source)); return l.find((x) => x.id === want)?.id || ""; }, app);
  // A small app that hardly changes. Any small one will do if it is gone.
  const pick = id || await S(async () => { const r = await FS.call("search", { q: "flashlight", only: ["fdroid"] }); const c = r.results[0]; FS.card(c); return c.from[0].id; });
  const key = await S((x) => Object.values(FS.REG).find((c) => c.from.some((q) => q.id === x)).key, pick); console.log("installing", pick);
  await S((k) => { FS.S.set.ask = false; FS.A.app(k); FS.A.get(k); }, key); await press("Install|Update"); await until("the app", () => has(pick)); ok("it installs an app"); await until("Open", () => S((k) => FS.own(FS.REG[k])?.opens, key)); await wait(800); shot("7-app");
  await S((k) => FS.A.open(FS.keyOf(FS.own(FS.REG[k]))), key); await until("the opened app", () => sh("shell", "dumpsys", "activity", "activities").includes(pick + "/")); await wait(1500); shot("8-opened"); ok("it opens it"); sh("shell", "monkey", "-p", ID, "-c", "android.intent.category.LAUNCHER", "1"); await wait(1500);
  await S((k) => { FS.A.remove(FS.keyOf(FS.own(FS.REG[k]))); }, key); await press("OK|Uninstall"); await until("it to go", () => !has(pick)); ok("it removes it");
  await S(() => FS.A.root("installed")); await wait(2500); shot("9-installed"); await S(() => FS.A.gosec("look")); await wait(1000); shot("10-colors"); await S(() => FS.A.theme("paper")); await wait(1200); shot("11-paper");
  sh("shell", "input", "keyevent", "BACK"); await wait(600); sh("shell", "input", "keyevent", "BACK"); await wait(800); ok("back goes back: " + await S(() => FS.S.stack[FS.S.stack.length - 1].v));
  await S(() => FS.A.root("fluid")); await until("the Fluid apps", () => S(() => FS.S.fluid?.filter((x) => x.can).length > 5)); await wait(800); shot("12-fluid"); ok("the Fluid apps have files for phones: " + await S(() => FS.S.fluid.filter((x) => x.can).length));
  fs.writeFileSync("test-results/log.txt", await S(() => FS.call("log"))); process.exit(0);
} catch (e) { console.log("FAIL", e.message); fs.writeFileSync("test-results/logcat.txt", sh("logcat", "-d", "-t", "4000")); process.exit(1); }
