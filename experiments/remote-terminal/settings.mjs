// Makes the test's keys once: node settings.mjs <relay address> <settings file>. The file holds secrets.
import { generateKeyPairSync, randomBytes } from "node:crypto";
import { writeFileSync } from "node:fs";

const [relayUrl, file] = process.argv.slice(2);
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const settings = {
  relayUrl,
  room: publicKey.export({ format: "jwk" }).x,
  roomPrivateKey: privateKey.export({ format: "pem", type: "pkcs8" }),
  encryptionKey: randomBytes(32).toString("base64url"),
};
writeFileSync(file, JSON.stringify(settings, null, 2), { mode: 0o600, flag: "wx" });
