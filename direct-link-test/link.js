// One side of a WebRTC data channel, and what both sides send on it. Nothing here prints an address.
import nodeDataChannel from "node-datachannel";

const CHUNK = 16 * 1024;
const BUFFERED = 4 * 1024 * 1024;

export function peer(name) {
  const pc = new nodeDataChannel.PeerConnection(name, { iceServers: ["stun:stun.cloudflare.com:3478"], maxMessageSize: 65536 });
  const gathered = new Promise((resolve) => pc.onGatheringStateChange((s) => s === "complete" && resolve()));
  const ended = new Promise((resolve) => pc.onStateChange((s) => (console.log(`state: ${s}`), ["failed", "closed", "disconnected"].includes(s) && resolve(s))));
  return { pc, ended, description: async () => (await gathered, JSON.stringify(pc.localDescription())) };
}

// Sends `size` bytes tagged with a request's id, waiting whenever the channel's buffer is full.
export async function sendBytes(dc, id, size) {
  for (let left = size; left > 0; ) {
    const n = Math.min(left, CHUNK - 4);
    const chunk = Buffer.alloc(n + 4, 1);
    chunk.writeUInt32LE(id);
    while (dc.bufferedAmount() > BUFFERED) await new Promise((r) => setTimeout(r, 1));
    dc.sendMessageBinary(chunk);
    left -= n;
  }
}
