// Asks several STUN servers from one socket which public port they see it on. The same one each time means this runner's
// network keeps one port for all destinations, so the Mac can open a direct link to it (rtc.js).
import { randomBytes } from "node:crypto";
import { createSocket } from "node:dgram";
import { lookup } from "node:dns/promises";

export const STUN_SERVERS = [["stun.cloudflare.com", 3478], ["stun.l.google.com", 19302], ["stun1.l.google.com", 3478]];
const ANSWER_WITHIN = 2000;
const MAPPED_ADDRESS = 0x20;
const COOKIE = 0x2112;

// The public port in a server's answer to request `id`; undefined for any other datagram.
function mappedPort(message, id) {
  if (message.length < 20 || !message.subarray(8, 20).equals(id)) return undefined;
  for (let at = 20; at + 8 <= message.length; at += 4 + Math.ceil(message.readUInt16BE(at + 2) / 4) * 4) {
    if (message.readUInt16BE(at) === MAPPED_ADDRESS) return message.readUInt16BE(at + 6) ^ COOKIE;
  }
}

async function ask(socket, host, port) {
  const { address } = await lookup(host, 4);
  const id = randomBytes(12);
  return new Promise((resolve) => {
    const read = (message) => {
      const found = mappedPort(message, id);
      if (found !== undefined) resolve(found);
    };
    socket.on("message", read);
    setTimeout(resolve, ANSWER_WITHIN);
    socket.send(Buffer.concat([Buffer.from("000100002112a442", "hex"), id]), port, address);
  });
}

// Whether two servers saw different ports. False when fewer than two answered, as another runner may do no better.
export async function portsDiffer(servers = STUN_SERVERS) {
  const socket = createSocket("udp4");
  await new Promise((resolve) => socket.bind(0, resolve));
  const seen = await Promise.all(servers.map(([host, port]) => ask(socket, host, port).catch(() => undefined)));
  socket.close();
  return new Set(seen.filter(Boolean)).size > 1;
}
