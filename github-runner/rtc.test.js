import { createSocket } from "node:dgram";
import { afterEach, describe, expect, it, vi } from "vitest";
import { portsDiffer } from "./public-port.js";
import { directLink } from "./rtc.js";
import { CONTROL } from "./tunnel.js";

const closing = [];
afterEach(() => {
  closing.splice(0).forEach((close) => close());
  vi.useRealTimers();
});

// A STUN server that says it sees each request come from `port`.
async function stunServer(port) {
  const socket = createSocket("udp4");
  socket.on("message", (request, from) => {
    const answer = Buffer.alloc(32);
    answer.writeUInt16BE(0x0101, 0);
    answer.writeUInt16BE(12, 2);
    request.copy(answer, 4, 4, 20);
    answer.writeUInt16BE(0x20, 20);
    answer.writeUInt16BE(8, 22);
    answer.writeUInt16BE(1, 24);
    answer.writeUInt16BE(port ^ 0x2112, 26);
    socket.send(answer, from.port, from.address);
  });
  await new Promise((resolve) => socket.bind(0, "127.0.0.1", resolve));
  closing.push(() => socket.close());
  return ["127.0.0.1", socket.address().port];
}

describe("the check of a runner's network", () => {
  it("finds a network that uses another port for each destination", async () => {
    expect(await portsDiffer([await stunServer(4000), await stunServer(4001)])).toBe(true);
  });

  it("carries on when the port stays the same, or only one server answers", async () => {
    expect(await portsDiffer([await stunServer(4000), await stunServer(4000)])).toBe(false);
    expect(await portsDiffer([await stunServer(4000), ["no-such-host.invalid", 1]])).toBe(false);
  });
});

// The parts of node-datachannel the link uses; each peer made is in `peers`.
function fakeLibrary() {
  const peers = [];
  class PeerConnection {
    channel = { up: false, sent: [], isOpen: () => this.channel.up, bufferedAmount: () => 0, sendMessageBinary: (f) => this.channel.sent.push(f), onOpen: (f) => (this.opened = f), onClosed: (f) => (this.channelClosed = f), onMessage: (f) => (this.message = f) };
    close = vi.fn();
    constructor() { peers.push(this); }
    onStateChange(f) { this.state = f; }
    onGatheringStateChange(f) { this.gathering = f; }
    localDescription() { return { sdp: "offer" }; }
    createDataChannel() { return this.channel; }
    setRemoteDescription(sdp) { this.answer = sdp; }
    open() { this.channel.up = true; this.opened(); }
  }
  return { peers, load: async () => ({ PeerConnection }) };
}

async function setUp() {
  vi.useFakeTimers();
  const { peers, load } = fakeLibrary();
  const tunnel = { send: vi.fn(), useDirect: vi.fn(), loseDirect: vi.fn(), directFrame: vi.fn() };
  const link = directLink(tunnel, load);
  closing.push(link.end);
  await vi.advanceTimersByTimeAsync(0);
  return { peers, tunnel, link };
}

describe("the direct link", () => {
  it("is offered through the tunnel, and carries frames once it opens", async () => {
    const { peers, tunnel, link } = await setUp();
    peers[0].gathering("complete");
    expect(tunnel.send).toHaveBeenCalledWith({ op: "rtc", sdp: "offer" }, undefined, { stream: CONTROL });
    link.answered("answer");
    expect(peers[0].answer).toBe("answer");
    expect(tunnel.useDirect).not.toHaveBeenCalled();
    peers[0].open();
    const [direct] = tunnel.useDirect.mock.calls[0];
    expect(direct.send(new Uint8Array([1]))).toBe(true);
    peers[0].channel.up = false;
    expect(direct.send(new Uint8Array([1]))).toBe(false);
  });

  it("gives way to the relay when it drops, and is offered again later", async () => {
    const { peers, tunnel } = await setUp();
    peers[0].open();
    peers[0].state("disconnected");
    peers[0].channelClosed();
    expect(tunnel.loseDirect).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(14_000);
    expect(peers.length).toBe(1);
    await vi.advanceTimersByTimeAsync(2000);
    expect(peers.length).toBe(2);
    expect(peers[0].close).toHaveBeenCalled();
  });

  it("is offered again later when the library refuses the Mac's answer, and the tunnel stays", async () => {
    const { peers, link } = await setUp();
    peers[0].setRemoteDescription = () => {
      throw new Error("Invalid candidate 192.0.2.1");
    };
    expect(() => link.answered("answer")).not.toThrow();
    await vi.advanceTimersByTimeAsync(16_000);
    expect(peers.length).toBe(2);
  });

  it("is given up with its tunnel", async () => {
    const { peers, link } = await setUp();
    peers[0].state("failed");
    link.end();
    await vi.advanceTimersByTimeAsync(600_000);
    expect(peers.length).toBe(1);
  });
});
