// Packs the phone relay (relay/) into dist/relay/bundle.json for the app to deploy to the owner's own Cloudflare
// account (src-tauri/src/remote/own_relay): the worker as one ES module, and each static file in base64 by the path
// the relay serves it at.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { build } from "vite";
import { relayAssets } from "../relay/assets.js";

const out = await build({
  configFile: false,
  logLevel: "warn",
  build: {
    write: false,
    minify: false,
    target: "esnext",
    lib: { entry: "relay/src/index.ts", formats: ["es"], fileName: () => "worker.js" },
    rollupOptions: { external: ["cloudflare:workers"] },
  },
});
const chunks = (Array.isArray(out) ? out : [out]).flatMap((o) => o.output).filter((o) => o.type === "chunk");
if (chunks.length !== 1) throw new Error(`The relay bundled into ${chunks.length} files, not 1.`);
const assets = Object.fromEntries(relayAssets().map(([path, file]) => [path, readFileSync(file).toString("base64")]));
mkdirSync("dist/relay", { recursive: true });
writeFileSync("dist/relay/bundle.json", JSON.stringify({ worker: chunks[0].code, assets }));
