// The key this run proves it is by, made from the repository's runner secret and the run's id as the Mac makes it
// (src-tauri/src/remote/runner/keys.rs). The workflow derives it in a step of its own, so the process that runs Claude
// never holds the secret, which could make the key of any run.
import { createHmac } from "node:crypto";
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const runPrivateKey = (secret, runId) => createHmac("sha256", Buffer.from(secret, "base64url")).update(`harness-runner:${runId}`).digest();

// The WebCrypto key pair of a 32-byte X25519 private key, which it imports only wrapped as PKCS #8.
export async function keyPair(privateBytes) {
  const pkcs8 = Buffer.concat([Buffer.from("302e020100300506032b656e04220420", "hex"), privateBytes]);
  const privateKey = await crypto.subtle.importKey("pkcs8", pkcs8, { name: "X25519" }, true, ["deriveBits"]);
  const { x } = await crypto.subtle.exportKey("jwk", privateKey);
  const publicKey = await crypto.subtle.importKey("raw", Buffer.from(x, "base64url"), { name: "X25519" }, true, []);
  return { privateKey, publicKey };
}

// `node key.js <file>`: writes this run's key to the file.
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { RUNNER_SECRET, RUN_ID } = process.env;
  if (!RUNNER_SECRET || !RUN_ID) throw new Error("RUNNER_SECRET and RUN_ID must be set.");
  writeFileSync(process.argv[2], runPrivateKey(RUNNER_SECRET, RUN_ID), { mode: 0o600 });
}
