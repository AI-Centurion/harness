// The encrypted messages between the Mac and the runner: AES-256-GCM under the shared key. Each one is bound to its
// direction, the connection's session id and its place in order, so the relay cannot replay, reorder or reflect one.
import { createCipheriv, createDecipheriv, randomBytes } from "node:crypto";

const context = (direction, session, count) => Buffer.from(`${direction}:${session}:${count}`);

export function encryptedChannel(key, session, sendDirection, receiveDirection) {
  let sent = 0;
  let received = 0;
  return {
    seal(message) {
      const iv = randomBytes(12);
      const cipher = createCipheriv("aes-256-gcm", key, iv).setAAD(context(sendDirection, session, sent++));
      const body = Buffer.concat([cipher.update(JSON.stringify(message)), cipher.final()]);
      return Buffer.concat([iv, cipher.getAuthTag(), body]);
    },
    open(frame) {
      const decipher = createDecipheriv("aes-256-gcm", key, frame.subarray(0, 12))
        .setAAD(context(receiveDirection, session, received++))
        .setAuthTag(frame.subarray(12, 28));
      return JSON.parse(Buffer.concat([decipher.update(frame.subarray(28)), decipher.final()]));
    },
  };
}

// The relay passes frames of at most 128 KiB, and a line of Claude's messages can be longer.
export function inBase64Chunks(bytes, send) {
  for (let at = 0; at < bytes.length; at += 60_000) send(bytes.subarray(at, at + 60_000).toString("base64"));
}
