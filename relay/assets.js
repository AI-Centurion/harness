// The static files of the relay, the loader and what it shares with the app (public/sw.js, the icons), and of the
// address phones open servers at (server-pages). Each is [path it is served at, file it comes from]. `node
// relay/assets.js <folder> <folder>` copies each worker's into a folder, as the relay's own build does; scripts/build-relay.js packs them for the app to deploy.
import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const relay = dirname(fileURLToPath(import.meta.url));
const loader = join(relay, "loader");
const serverPages = join(relay, "server-pages");
const pub = join(relay, "..", "public");

const scripts = (folder) => readdirSync(folder).filter((f) => f.endsWith(".js") && !f.endsWith(".test.js"));

export function relayAssets() {
  const icons = readdirSync(pub).filter((f) => f.endsWith(".png"));
  return [
    ["/index.html", join(loader, "index.html")],
    ...scripts(loader).map((f) => [`/loader/${f}`, join(loader, f)]),
    ["/sw.js", join(pub, "sw.js")],
    ...icons.map((f) => [`/${f}`, join(pub, f)]),
  ].sort(([a], [b]) => a.localeCompare(b));
}

export function serverPagesAssets() {
  return [
    ...["open.html", "closed.html", "sw.js"].map((f) => [`/__harness/${f}`, join(serverPages, f)]),
    ...scripts(serverPages).filter((f) => f !== "sw.js").map((f) => [`/__harness/pages/${f}`, join(serverPages, f)]),
    ...scripts(loader).filter((f) => f !== "loader.js").map((f) => [`/__harness/loader/${f}`, join(loader, f)]),
  ].sort(([a], [b]) => a.localeCompare(b));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [relayFolder, serverPagesFolder] = process.argv.slice(2);
  const files = [...relayAssets().map((f) => [relayFolder, ...f]), ...serverPagesAssets().map((f) => [serverPagesFolder, ...f])];
  for (const [folder, path, file] of files) {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    copyFileSync(file, join(folder, path));
  }
}
