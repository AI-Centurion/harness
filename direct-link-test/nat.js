// Asks several STUN servers from one socket which public port they see. The same port each time means a direct link
// can be opened to it; a different one means the network picks a port per destination. Prints no address.
import dgram from "node:dgram";
import { lookup } from "node:dns/promises";
import { randomBytes } from "node:crypto";

const SERVERS = [["stun.cloudflare.com", 3478], ["stun.l.google.com", 19302], ["stun1.l.google.com", 3478]];
const socket = dgram.createSocket("udp4");
await new Promise((resolve) => socket.bind(0, resolve));
const seen = [];
for (const [host, port] of SERVERS) {
  const { address } = await lookup(host, 4);
  const id = randomBytes(12);
  const reply = new Promise((resolve) => {
    socket.on("message", (m) => {
      if (!m.subarray(8, 20).equals(id)) return;
      for (let i = 20; i + 4 <= m.length; i += 4 + Math.ceil(m.readUInt16BE(i + 2) / 4) * 4)
        if (m.readUInt16BE(i) === 0x20) resolve({ port: m.readUInt16BE(i + 6) ^ 0x2112, ip: m.readUInt32BE(i + 8) });
    });
    setTimeout(resolve, 2000);
  });
  socket.send(Buffer.concat([Buffer.from("000100002112a442", "hex"), id]), port, address);
  seen.push(await reply);
}
const got = seen.filter(Boolean);
console.log(`nat: ${got.length} answers, same port: ${new Set(got.map((s) => s.port)).size === 1}, same address: ${new Set(got.map((s) => s.ip)).size === 1}, keeps local port: ${got[0]?.port === socket.address().port}`);
process.exit(0);
