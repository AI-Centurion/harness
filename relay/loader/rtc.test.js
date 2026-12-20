import { expect, test, vi } from "vitest";
import { goDirect } from "./rtc.js";

// A browser's peer connection whose channel opens, or closes, as soon as the answer is set.
function fakePeer({ opens = true } = {}) {
  const made = [];
  class Peer {
    iceGatheringState = "complete";
    localDescription = null;
    remote = null;
    close = vi.fn();
    constructor(config) {
      this.config = config;
      made.push(this);
    }
    createDataChannel(label, options) {
      const listeners = {};
      this.dc = { label, options, readyState: "connecting", addEventListener: (k, f) => (listeners[k] = f), fire: (k) => listeners[k]?.() };
      return this.dc;
    }
    async createOffer() {
      return { type: "offer", sdp: "v=0 offer" };
    }
    async setLocalDescription(d) {
      this.localDescription = d;
    }
    async setRemoteDescription(d) {
      this.remote = d;
      queueMicrotask(() => {
        this.dc.readyState = opens ? "open" : "closed";
        this.dc.fire(opens ? "open" : "close");
      });
    }
  }
  return { Peer, made };
}

const fakeLink = (header) => ({
  closed: false,
  direct: null,
  request: vi.fn(async () => ({ header })),
  useDirect: vi.fn(function (dc, close) {
    this.direct = { dc, close };
  }),
});

test("offers through the tunnel and moves the link onto the channel once it opens", async () => {
  const { Peer, made } = fakePeer();
  const link = fakeLink({ status: 200, sdp: "v=0 answer" });
  expect(await goDirect(link, Peer)).toBe(true);
  const [pc] = made;
  expect(pc.config.iceServers[0].urls).toMatch(/^stun:/);
  expect(pc.dc.options).toEqual({ ordered: true });
  expect(pc.dc.binaryType).toBe("arraybuffer");
  expect(link.request).toHaveBeenCalledWith({ op: "rtc", sdp: "v=0 offer" });
  expect(pc.remote).toEqual({ type: "answer", sdp: "v=0 answer" });
  expect(link.direct.dc).toBe(pc.dc);
  link.direct.close();
  expect(pc.close).toHaveBeenCalled();
});

test("stays on the relay when the Mac refuses the offer", async () => {
  const { Peer, made } = fakePeer();
  const link = fakeLink({ status: 403 });
  expect(await goDirect(link, Peer)).toBe(false);
  expect(made[0].close).toHaveBeenCalled();
  expect(link.useDirect).not.toHaveBeenCalled();
});

test("stays on the relay when the channel closes instead of opening", async () => {
  const { Peer, made } = fakePeer({ opens: false });
  const link = fakeLink({ status: 200, sdp: "v=0 answer" });
  expect(await goDirect(link, Peer)).toBe(false);
  expect(made[0].close).toHaveBeenCalled();
});

test("does nothing in a browser without WebRTC, or for a closed link", async () => {
  expect(await goDirect(fakeLink({}), undefined)).toBe(false);
  const { Peer, made } = fakePeer();
  expect(await goDirect({ ...fakeLink({}), closed: true }, Peer)).toBe(false);
  expect(made).toEqual([]);
});
