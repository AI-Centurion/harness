import { expect, test, vi } from "vitest";
import { Assembler, frames } from "./frames.js";
import { Link } from "./link.js";

// A cipher that seals nothing, so the tests read the frames' plaintexts.
const plain = { seal: async (p) => p, open: async (f) => f };

const path = (readyState) => ({ readyState, sent: [], send(b) { this.sent.push(b); }, close: vi.fn() });
const socket = () => path(WebSocket.OPEN);
const channel = () => path("open");

const read = (sent) => {
  const a = new Assembler();
  return sent.map((f) => a.take(f)).filter(Boolean).map((g) => ({ stream: g.stream, ...g.message?.header }));
};
const frame = (stream, header) => frames(stream, { header }, false)[0];

function setUp() {
  const ws = socket();
  const link = new Link(ws, plain);
  const got = [];
  link.stream({ op: "terminal" }, undefined, (h) => got.push(h.n), () => got.push("end"));
  return { ws, link, got };
}

test("the page's frames go through the relay until it moved, with `moved` the last one there", async () => {
  const { ws, link } = setUp();
  const dc = channel();
  link.useDirect(dc, vi.fn());
  link.send(1, { header: { n: 2 } }, false);
  await link.sending;
  expect(read(ws.sent)).toEqual([{ stream: 1, op: "terminal" }, { stream: 0, op: "moved" }]);
  expect(read(dc.sent)).toEqual([{ stream: 1, n: 2 }]);
});

test("the channel's frames wait until the Mac says it moved, and come before what follows", async () => {
  const { ws, link, got } = setUp();
  const dc = channel();
  link.useDirect(dc, vi.fn());
  dc.onmessage({ data: frame(1, { n: 2 }) });
  ws.onmessage({ data: frame(1, { n: 1 }) });
  await link.receiving;
  expect(got).toEqual([1]);
  ws.onmessage({ data: frame(0, { op: "moved" }) });
  dc.onmessage({ data: frame(1, { n: 3 }) });
  await link.receiving;
  expect(got).toEqual([1, 2, 3]);
});

test("a channel that closes before either side moved is let go, and the tunnel stays on the relay", async () => {
  const { link } = setUp();
  const dc = channel();
  const close = vi.fn();
  link.useDirect(dc, close);
  dc.readyState = "closed";
  dc.onclose();
  await link.sending;
  expect(close).toHaveBeenCalled();
  expect(link.closed).toBe(false);
  expect(link.direct).toBe(null);
  expect(link.out).toBe(link.ws);
});

test("a channel that closes after the page moved ends the tunnel", async () => {
  const { ws, link, got } = setUp();
  const dc = channel();
  const close = vi.fn();
  link.useDirect(dc, close);
  await link.sending;
  dc.onclose();
  expect(link.closed).toBe(true);
  expect(ws.close).toHaveBeenCalled();
  expect(close).toHaveBeenCalled();
  expect(got).toEqual(["end"]);
});

test("the Mac moving with no channel here ends the tunnel", async () => {
  const { ws, link } = setUp();
  ws.onmessage({ data: frame(0, { op: "moved" }) });
  await link.receiving;
  expect(link.closed).toBe(true);
});

test("a closed tunnel, or one that has a channel, lets a new channel go", () => {
  const { link } = setUp();
  link.useDirect(channel(), vi.fn());
  const second = vi.fn();
  link.useDirect(channel(), second);
  expect(second).toHaveBeenCalled();
  link.end();
  const late = vi.fn();
  link.useDirect(channel(), late);
  expect(late).toHaveBeenCalled();
});
