// Runs last, and is written so that even an old engine understands it. Says what to do when the screens can't run.
if (typeof FS === "undefined" || !FS.A) {
  var phone = /Android/.test(navigator.userAgent), box = document.getElementById("app");
  box.style.cssText = "display:block;padding:72px 28px;font:17px/1.5 sans-serif";
  box.innerHTML = "<h1 style='font-size:26px'>One update first</h1><p>" + (phone ? "FluidStore is drawn by a part of your phone called <b>Android System WebView</b>, and yours is too old.</p><p>Open Google Play, or the store that came with your phone, search for <b>Android System WebView</b> and update it. If you have Chrome, update that too. Then open FluidStore again." : "FluidStore is drawn by a part of your computer called <b>WebView</b>, and yours is too old. Install your system's updates, then open FluidStore again.") + "</p>";
}
