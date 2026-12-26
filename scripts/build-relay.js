// Packs the relay and the address phones open servers at (relay/) into dist/relay/bundle.json for the app to deploy to
// the owner's own Cloudflare account (src-tauri/src/remote/own_relay): each worker as one ES module, and each of its
// static files in base64 by the path it is served at.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { build } from "vite";
import { relayAssets, serverPagesAssets } from "../relay/assets.js";

async function pack(entry, files) {
  const out = await build({
    configFile: false,
    logLevel: "warn",
    build: {
      write: false,
      minify: false,
      target: "esnext",
      lib: { entry, formats: ["es"], fileName: () => "worker.js" },
      rollupOptions: { external: ["cloudflare:workers"] },
    },
  });
  const chunks = (Array.isArray(out) ? out : [out]).flatMap((o) => o.output).filter((o) => o.type === "chunk");
  if (chunks.length !== 1) throw new Error(`${entry} bundled into ${chunks.length} files, not 1.`);
  const assets = Object.fromEntries(files.map(([path, file]) => [path, readFileSync(file).toString("base64")]));
  return { worker: chunks[0].code, assets };
}

const bundle = {
  relay: await pack("relay/src/index.ts", relayAssets()),
  serverPages: await pack("relay/server-pages/worker.ts", serverPagesAssets()),
};
mkdirSync("dist/relay", { recursive: true });
writeFileSync("dist/relay/bundle.json", JSON.stringify(bundle));
