import { afterEach, describe, expect, it, vi } from "vitest";
import { Assembler, frames } from "../relay/loader/frames.js";
import { concat } from "../relay/loader/window.js";
import { RelayPace } from "../relay/loader/pace.js";
import { FairQueue } from "./sending.js";
import { CONTROL, Tunnel } from "./tunnel.js";

const numbered = (n, bytes) => {
  const head = new Uint8Array(8);
  new DataView(head.buffer).setBigUint64(0, BigInt(n));
  return concat(head, bytes);
};
// Numbers the frames and encrypts nothing.
function plainCipher() {
  let next = 0;
  return { seal: async (plain) => numbered(next++, plain), open: async (frame) => frame.subarray(8) };
}
const read = (sent) => {
  const assembler = new Assembler();
  const inOrder = [...sent].sort((a, b) => Number(new DataView(a.buffer).getBigUint64(0) - new DataView(b.buffer).getBigUint64(0)));
  return inOrder.map((f) => assembler.take(f.subarray(8))).filter(Boolean).map((m) => m.message?.header.n ?? m.message?.header.op);
};

const open = [];
afterEach(() => open.splice(0).forEach((t) => t.ended()));

function setUp() {
  const socket = { readyState: WebSocket.OPEN, bufferedAmount: 0, sent: [], send(f) { this.sent.push(f); }, close: vi.fn() };
  const got = [];
  const tunnel = new Tunnel(socket, plainCipher(), {}, async ({ message }) => got.push(message.header.n));
  open.push(tunnel);
  const direct = { up: true, sent: [], send(f) { return this.up && !!this.sent.push(f); }, bufferedAmount: () => 0, close: vi.fn() };
  return { socket, tunnel, got, direct };
}
const fromMac = (n, header, stream = 1) => numbered(n, frames(stream, { header }, false)[0]);
const settled = () => new Promise((resolve) => setTimeout(resolve, 20));

describe("a tunnel with two paths", () => {
  it("reads frames in order whichever path is faster, each once", async () => {
    const { tunnel, got } = setUp();
    await tunnel.arrived(fromMac(1, { n: 1 }), true);
    await tunnel.arrived(fromMac(2, { n: 2 }), true);
    expect(got).toEqual([]);
    await tunnel.arrived(fromMac(0, { n: 0 }), false);
    await tunnel.arrived(fromMac(1, { n: 1 }), false);
    expect(got).toEqual([0, 1, 2]);
  });

  it("sends what a dropped direct link may have lost again through the relay, and goes on there", async () => {
    const { tunnel, socket, direct } = setUp();
    tunnel.useDirect(direct);
    tunnel.send({ n: 0 });
    tunnel.send({ n: 1 });
    await settled();
    expect(socket.sent).toEqual([]);
    await tunnel.arrived(fromMac(0, { op: "received", upTo: 1 }, CONTROL), true);
    direct.up = false;
    tunnel.send({ n: 2 });
    await settled();
    expect(direct.close).toHaveBeenCalled();
    expect(read(socket.sent)).toEqual([1, 2, "direct lost"]);
  });

  it("tells the Mac what came over the direct link, not over the relay", async () => {
    const { tunnel, socket } = setUp();
    await tunnel.arrived(fromMac(0, { n: 0 }), false);
    tunnel.confirm();
    await tunnel.arrived(fromMac(1, { n: 1 }), true);
    tunnel.confirm();
    await settled();
    expect(read(socket.sent)).toEqual(["received"]);
  });

  it("stops at a frame that never comes", async () => {
    const { tunnel } = setUp();
    const late = (async () => {
      for (let n = 1; ; n++) await tunnel.arrived(fromMac(n, { n }), true);
    })();
    await expect(late).rejects.toThrow("missing");
  });
});

describe("the order and pace messages leave in", () => {
  it("takes from each stream in turn", () => {
    const queue = new FairQueue();
    for (const n of [1, 2, 3]) queue.add(5, { message: `file ${n}` });
    queue.add(7, { message: "reload" });
    const sent = [];
    for (let next; (next = queue.take()); ) sent.push(next.message);
    expect(sent).toEqual(["file 1", "reload", "file 2", "file 3"]);
  });

  it("stays under what the relay takes a second", () => {
    let now = 0;
    const pace = new RelayPace(() => now);
    let bytes = 0;
    while (now < 10_000) {
      now += pace.wait(60_000);
      bytes += 60_000;
    }
    // relay/src/limits.ts: 8 MB a second, and 16 MB at once.
    expect(bytes).toBeLessThan(80 * 1024 * 1024);
    expect(bytes).toBeGreaterThan(50 * 1024 * 1024);
  });
});
