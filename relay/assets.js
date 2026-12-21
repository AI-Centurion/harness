// The relay's static files: the loader and what it shares with the app (public/sw.js, the icons). Each is
// [path the relay serves it at, file it comes from]. `node relay/assets.js <folder>` copies them into <folder>, as
// the relay's own build does; scripts/build-relay.js packs them for the app to deploy.
import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const relay = dirname(fileURLToPath(import.meta.url));
const loader = join(relay, "loader");
const pub = join(relay, "..", "public");

export function relayAssets() {
  const loaderScripts = readdirSync(loader).filter((f) => f.endsWith(".js") && !f.endsWith(".test.js"));
  const icons = readdirSync(pub).filter((f) => f.endsWith(".png"));
  return [
    ["/index.html", join(loader, "index.html")],
    ...loaderScripts.map((f) => [`/loader/${f}`, join(loader, f)]),
    ["/sw.js", join(pub, "sw.js")],
    ...icons.map((f) => [`/${f}`, join(pub, f)]),
  ].sort(([a], [b]) => a.localeCompare(b));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const out = process.argv[2];
  for (const [path, file] of relayAssets()) {
    mkdirSync(dirname(join(out, path)), { recursive: true });
    copyFileSync(file, join(out, path));
  }
}
