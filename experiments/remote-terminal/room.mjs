// The Mac's side of the test relay: claims the room by signing the relay's challenge, then carries encrypted messages
// to and from the one runner that joins.
import { createPrivateKey, randomBytes, sign } from "node:crypto";
import { readFileSync } from "node:fs";
import { encryptedChannel } from "./frames.mjs";

export function claimRoom(settingsFile, { onRunner, onMessage, onEnd }) {
  const settings = JSON.parse(readFileSync(settingsFile, "utf8"));
  const roomKey = createPrivateKey(settings.roomPrivateKey);
  const key = Buffer.from(settings.encryptionKey, "base64url");
  const socket = new WebSocket(`${settings.relayUrl.replace(/^http/, "ws")}/r/${settings.room}/mac`);
  socket.binaryType = "arraybuffer";
  let runner; // { id, channel }

  function onRelayNotice({ challenge, open, closed }) {
    if (challenge) {
      const signature = sign(null, Buffer.from(`harness-relay-claim:${settings.room}:${challenge}`), roomKey);
      socket.send(JSON.stringify({ signature: signature.toString("base64url") }));
    }
    if (open) startChannel(Buffer.from(open, "hex"));
    if (closed && runner?.id.toString("hex") === closed) onEnd("The runner disconnected.");
  }

  function startChannel(id) {
    const session = randomBytes(16).toString("hex");
    const channel = encryptedChannel(key, session, "mac", "runner");
    runner = { id, channel };
    // The session id is public: it only makes this connection's messages differ from every other's.
    socket.send(Buffer.concat([id, Buffer.from(session)]));
    onRunner({ send: (message) => socket.send(Buffer.concat([id, channel.seal(message)])) });
  }

  socket.onmessage = ({ data }) => {
    // The relay's answer to the keep-alive ping is the one notice that is not JSON.
    if (typeof data === "string") return void (data !== "pong" && onRelayNotice(JSON.parse(data)));
    const frame = Buffer.from(data);
    if (runner?.id.equals(frame.subarray(0, 8))) onMessage(runner.channel.open(frame.subarray(8)));
  };
  socket.onclose = ({ reason }) => onEnd(reason || "The relay closed the connection.");
  setInterval(() => socket.readyState === WebSocket.OPEN && socket.send("ping"), 30_000);
}
