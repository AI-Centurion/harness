import { afterEach, describe, expect, it, vi } from "vitest";
import { STUN_SERVERS } from "./public-port.js";
import { directLink } from "./rtc.js";
import { CONTROL } from "./tunnel.js";

const ending = [];
afterEach(() => {
  ending.splice(0).forEach((end) => end());
  vi.useRealTimers();
});

// The parts of node-datachannel the link uses; each peer made is in `peers`, with what it was made with.
function fakeLibrary() {
  const peers = [];
  class PeerConnection {
    channel = {
      up: false,
      buffered: 7,
      sent: [],
      isOpen: () => this.channel.up,
      bufferedAmount: () => this.channel.buffered,
      sendMessageBinary: (f) => this.channel.sent.push(f),
      onOpen: (f) => (this.opened = f),
      onClosed: (f) => (this.channelClosed = f),
      onMessage: (f) => (this.message = f),
    };
    close = vi.fn();
    constructor(...made) {
      this.made = made;
      peers.push(this);
    }
    onStateChange(f) { this.state = f; }
    onGatheringStateChange(f) { this.gathering = f; }
    localDescription() { return { sdp: `offer ${peers.indexOf(this)}` }; }
    createDataChannel(label) { this.label = label; return this.channel; }
    setRemoteDescription(sdp, type) { this.answer = [sdp, type]; }
    open() { this.channel.up = true; this.opened(); }
  }
  return { peers, load: vi.fn(async () => ({ PeerConnection })) };
}

async function setUp(library = fakeLibrary()) {
  vi.useFakeTimers();
  const tunnel = { send: vi.fn(), useDirect: vi.fn(), loseDirect: vi.fn(), directFrame: vi.fn() };
  const link = directLink(tunnel, library.load);
  ending.push(link.end);
  await vi.advanceTimersByTimeAsync(0);
  return { ...library, tunnel, link };
}

describe("a runner's direct link", () => {
  it("is offered on the first STUN server, as one data channel that takes a sealed frame", async () => {
    const { peers } = await setUp();
    const [host, port] = STUN_SERVERS[0];
    expect(peers).toHaveLength(1);
    expect(peers[0].made).toEqual(["runner", { iceServers: [`stun:${host}:${port}`], maxMessageSize: 65_536 }]);
    expect(peers[0].label).toBe("tunnel");
  });

  it("sends its offer only once it has gathered every address", async () => {
    const { peers, tunnel } = await setUp();
    peers[0].gathering("in-progress");
    expect(tunnel.send).not.toHaveBeenCalled();
    peers[0].gathering("complete");
    expect(tunnel.send.mock.calls).toEqual([[{ op: "rtc", sdp: "offer 0" }, undefined, { stream: CONTROL }]]);
  });

  it("gives the Mac's answer to the peer it offered", async () => {
    const { peers, link } = await setUp();
    link.answered("answer");
    expect(peers[0].answer).toEqual(["answer", "answer"]);
  });

  it("hands the tunnel what the Mac sends, but no text", async () => {
    const { peers, tunnel } = await setUp();
    peers[0].message("text");
    expect(tunnel.directFrame).not.toHaveBeenCalled();
    peers[0].message(new Uint8Array([1, 2]).buffer);
    expect(tunnel.directFrame.mock.calls).toEqual([[new Uint8Array([1, 2])]]);
  });

  it("gives the tunnel a way to send, to see what waits, and to close", async () => {
    const { peers, tunnel } = await setUp();
    peers[0].open();
    expect(tunnel.useDirect).toHaveBeenCalledTimes(1);
    const [direct] = tunnel.useDirect.mock.calls[0];
    expect(direct.send(new Uint8Array([1]))).toBe(true);
    expect(peers[0].channel.sent).toEqual([new Uint8Array([1])]);
    expect(direct.bufferedAmount()).toBe(7);
    peers[0].channel.sendMessageBinary = () => {
      throw new Error("closed");
    };
    expect(direct.send(new Uint8Array([2]))).toBe(false);
    peers[0].channel.up = false;
    expect(direct.bufferedAmount()).toBe(0);
    direct.close();
    expect(tunnel.loseDirect.mock.calls).toEqual([[true]]);
  });

  it("drops when the peer is disconnected, failed or closed, but not on other states", async () => {
    for (const state of ["disconnected", "failed", "closed"]) {
      const { peers, tunnel } = await setUp();
      peers[0].state("connected");
      peers[0].state("connecting");
      expect(tunnel.loseDirect).not.toHaveBeenCalled();
      peers[0].state(state);
      expect(tunnel.loseDirect.mock.calls).toEqual([[true]]);
      ending.splice(0).forEach((end) => end());
    }
  });

  it("closes a dropped peer only after the library's callback, and drops it once", async () => {
    const { peers, tunnel, link } = await setUp();
    peers[0].channelClosed();
    expect(peers[0].close).not.toHaveBeenCalled();
    peers[0].state("closed");
    link.answered("late");
    expect(peers[0].answer).toBeUndefined();
    await vi.advanceTimersByTimeAsync(0);
    expect(peers[0].close).toHaveBeenCalledTimes(1);
    expect(tunnel.loseDirect).toHaveBeenCalledTimes(1);
  });

  it("waits twice as long after each failed try, up to five minutes, and 15 seconds again once one opens", async () => {
    const { peers } = await setUp();
    const waits = [15_000, 30_000, 60_000, 120_000, 240_000, 300_000, 300_000];
    for (const [i, wait] of waits.entries()) {
      peers[i].state("failed");
      await vi.advanceTimersByTimeAsync(wait - 1);
      expect(peers).toHaveLength(i + 1);
      await vi.advanceTimersByTimeAsync(1);
      expect(peers).toHaveLength(i + 2);
    }
    const last = peers.at(-1);
    last.open();
    last.state("failed");
    await vi.advanceTimersByTimeAsync(15_000);
    expect(peers.at(-1)).not.toBe(last);
  });

  it("ignores what an old peer says once a new one is offered", async () => {
    const { peers, tunnel } = await setUp();
    peers[0].state("failed");
    await vi.advanceTimersByTimeAsync(15_000);
    peers[0].gathering("complete");
    peers[0].open();
    peers[0].state("failed");
    expect(tunnel.send).not.toHaveBeenCalled();
    expect(tunnel.useDirect).not.toHaveBeenCalled();
    expect(tunnel.loseDirect).toHaveBeenCalledTimes(1);
  });

  it("drops a try whose answer the library refuses", async () => {
    const { peers, tunnel, link } = await setUp();
    peers[0].setRemoteDescription = () => {
      throw new Error("Invalid candidate 192.0.2.1");
    };
    link.answered("answer");
    expect(tunnel.loseDirect.mock.calls).toEqual([[true]]);
  });

  it("is ended with its tunnel: the peer closes and no try follows", async () => {
    const { peers, tunnel, link } = await setUp();
    link.end();
    expect(peers[0].close).toHaveBeenCalledTimes(1);
    peers[0].state("failed");
    expect(tunnel.loseDirect).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(600_000);
    expect(peers).toHaveLength(1);
  });

  it("ends without a peer, and stops the next try", async () => {
    const { peers, link } = await setUp();
    peers[0].state("failed");
    await vi.advanceTimersByTimeAsync(0);
    link.end();
    expect(peers[0].close).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(600_000);
    expect(peers).toHaveLength(1);
  });

  it("makes no peer when it ends while the library loads", async () => {
    vi.useFakeTimers();
    const library = fakeLibrary();
    let loaded;
    const load = () => new Promise((resolve) => (loaded = resolve));
    const link = directLink({}, load);
    link.end();
    loaded(await library.load());
    await vi.advanceTimersByTimeAsync(0);
    expect(library.peers).toEqual([]);
  });

  it("carries on on the relay when the library does not load", async () => {
    vi.useFakeTimers();
    const link = directLink({}, () => Promise.reject(new Error("no library")));
    ending.push(link.end);
    await vi.advanceTimersByTimeAsync(0);
    expect(() => link.answered("answer")).not.toThrow();
  });

  it("tries again when the library does not load for a later try", async () => {
    const library = fakeLibrary();
    const { peers } = await setUp(library);
    library.load.mockRejectedValueOnce(new Error("no library"));
    peers[0].state("failed");
    await vi.advanceTimersByTimeAsync(15_000);
    expect(library.load).toHaveBeenCalledTimes(2);
    expect(peers).toHaveLength(1);
  });
});
