// Run in Discord's web page once the user has signed in (src-tauri/src/inbox/discord.rs): gives the account's token, or
// null while the page has none. Discord's app takes localStorage away from its own window, so a new frame's copy is read;
// while the app runs it may keep the token only in memory, so its webpack modules are asked for it next.
(() => {
  try {
    const frame = document.createElement("iframe");
    frame.style.display = "none";
    document.body.appendChild(frame);
    const kept = frame.contentWindow.localStorage.getItem("token");
    frame.remove();
    if (kept) return JSON.parse(kept);
  } catch (e) {}
  try {
    let token = null;
    const chunks = window.webpackChunkdiscord_app;
    chunks.push([[Symbol()], {}, (require) => {
      for (const module of Object.values(require.c || {})) {
        const exports = module && module.exports;
        for (const candidate of [exports, exports && exports.default, ...Object.values(exports || {})]) {
          if (!token && candidate && typeof candidate.getToken === "function") {
            const found = candidate.getToken();
            if (typeof found === "string" && found) token = found;
          }
        }
      }
    }]);
    chunks.pop();
    return token;
  } catch (e) {
    return null;
  }
})()
