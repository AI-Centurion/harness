// Encrypts the connection details the two sides exchange, as the repository and its artifacts are public.
import { createCipheriv, createDecipheriv, createPublicKey, diffieHellman, hkdfSync, randomBytes } from "node:crypto";

export const exportKey = (key) => key.export({ type: "spki", format: "der" }).toString("base64");
export const importKey = (text) => createPublicKey({ key: Buffer.from(text, "base64"), type: "spki", format: "der" });

const secret = (privateKey, publicKey, use) =>
  Buffer.from(hkdfSync("sha256", diffieHellman({ privateKey, publicKey }), "", `direct-link-test ${use}`, 32));

export function seal(privateKey, publicKey, use, text) {
  const iv = randomBytes(12);
  const cipher = createCipheriv("aes-256-gcm", secret(privateKey, publicKey, use), iv);
  const body = Buffer.concat([cipher.update(text, "utf8"), cipher.final()]);
  return Buffer.concat([iv, cipher.getAuthTag(), body]).toString("base64");
}

export function open(privateKey, publicKey, use, sealed) {
  const bytes = Buffer.from(sealed, "base64");
  const decipher = createDecipheriv("aes-256-gcm", secret(privateKey, publicKey, use), bytes.subarray(0, 12));
  decipher.setAuthTag(bytes.subarray(12, 28));
  return Buffer.concat([decipher.update(bytes.subarray(28)), decipher.final()]).toString("utf8");
}
