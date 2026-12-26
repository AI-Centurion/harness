import { expect, test, vi } from "vitest";
import { openSocket } from "./sockets.js";

async function opened() {
  const stream = { send: vi.fn() };
  const mac = { stream: async (header, onMessage, onEnd) => (Object.assign(stream, { header, onMessage, onEnd }), stream) };
  const on = { open: vi.fn(), message: vi.fn(), close: vi.fn() };
  const socket = openSocket(mac, { header: () => "sid=1" }, "/ws?a=1", ["vite-hmr", "other"], on);
  await Promise.resolve();
  return { stream, on, socket };
}

test("a socket asks for its path with the server's cookies", async () => {
  const { stream, on } = await opened();
  expect(stream.header).toEqual({ op: "socket", path: "/ws?a=1", protocols: "vite-hmr, other", cookie: "sid=1" });
  stream.onMessage({ open: true, protocol: "vite-hmr" });
  expect(on.open).toHaveBeenCalledWith("vite-hmr");
});

test("text and bytes go both ways as they are", async () => {
  const { stream, on, socket } = await opened();
  const bytes = new Uint8Array([1, 2]);
  socket.send("hé");
  socket.send(bytes);
  expect(stream.send.mock.calls).toEqual([[{ text: true }, new TextEncoder().encode("hé")], [{}, bytes]]);
  stream.onMessage({ text: true }, new TextEncoder().encode("hé"));
  stream.onMessage({}, bytes);
  expect(on.message.mock.calls).toEqual([["hé"], [bytes]]);
});

test("the Mac hears how much was taken, so a busy socket goes on", async () => {
  const { stream } = await opened();
  stream.onMessage({}, new Uint8Array(100 * 1024));
  stream.onMessage({}, new Uint8Array(100 * 1024));
  await Promise.resolve();
  expect(stream.send.mock.calls).toEqual([[{ taken: 200 * 1024 }]]);
});

test("a socket closes once: cleanly by the server, or as lost when the stream ends", async () => {
  const clean = await opened();
  clean.stream.onMessage({ close: 1001, reason: "bye" });
  clean.stream.onEnd();
  expect(clean.on.close.mock.calls).toEqual([[1001, "bye", true]]);
  const lost = await opened();
  lost.stream.onEnd();
  expect(lost.on.close.mock.calls).toEqual([[1006, "", false]]);
});
