import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import * as net from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer as createTlsServer } from "node:tls";
import { afterEach, describe, expect, it, vi } from "vitest";
import { connections, WINDOW } from "./connections.js";

const sockets = vi.hoisted(() => []);
vi.mock("node:net", async (original) => {
  const actual = await original();
  const connect = (...args) => {
    const socket = actual.connect(...args);
    vi.spyOn(socket, "setNoDelay");
    sockets.push(socket);
    return socket;
  };
  return { ...actual, connect };
});

const closing = [];
afterEach(() => {
  sockets.splice(0);
  closing.splice(0).forEach((close) => close());
});

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const until = async (done) => {
  for (let i = 0; i < 300 && !done(); i++) await wait(10);
  expect(done()).toBe(true);
};

async function listen(server) {
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  closing.push(() => server.close());
  return server.address().port;
}

// The runner's connections to the servers at `listed` (port to address), and what it sends the Mac on the tunnel.
function open(listed, tunnel = true) {
  const sent = [];
  const link = { send: (header, body, { stream, end }) => sent.push({ header, body: Buffer.from(body ?? []), stream, end }) };
  const opened = connections((port) => listed[port], () => (tunnel ? link : null));
  closing.push(() => opened.closeAll());
  const give = (stream, header, body = new Uint8Array(), end = false) => opened.receive({ stream, message: header && { header, body }, end });
  const data = () => Buffer.concat(sent.filter((m) => m.header?.op === "data").map((m) => m.body));
  const taken = () => sent.filter((m) => m.header?.op === "taken").map((m) => m.header.bytes);
  return { opened, sent, give, data, taken };
}

// A server that keeps what each connection writes, and its connections.
async function recording(onConnect = () => {}) {
  const got = [];
  const connected = [];
  const server = net.createServer((socket) => {
    connected.push(socket);
    socket.on("data", (d) => got.push(d.toString()));
    onConnect(socket);
  });
  const port = await listen(server);
  return { port, got, connected, address: `http://localhost:${port}` };
}

function selfSigned() {
  const folder = mkdtempSync(join(tmpdir(), "harness-tls-"));
  const [key, cert] = [join(folder, "key.pem"), join(folder, "cert.pem")];
  execFileSync("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "1", "-subj", "/CN=localhost"], { stdio: "ignore" });
  return { key: readFileSync(key), cert: readFileSync(cert) };
}

describe("a runner's connections to its servers", () => {
  it("refuses a port it does not list, in one message that ends the stream", () => {
    const { sent, give } = open({});
    give(3, { op: "connect", port: 9 });
    expect(sent).toEqual([{ header: { op: "refused", why: "This runner lists no server at that port." }, body: Buffer.alloc(0), stream: 3, end: true }]);
  });

  it("sends nothing while there is no tunnel", () => {
    const { sent, give } = open({}, false);
    expect(() => give(3, { op: "connect", port: 9 })).not.toThrow();
    expect(sent).toEqual([]);
  });

  it("opens no connection on the tunnel's own streams", async () => {
    const server = await recording((socket) => socket.write("hi"));
    const { sent, give } = open({ [server.port]: server.address });
    give(1, { op: "connect", port: server.port });
    give(0, { op: "connect", port: server.port });
    await wait(50);
    expect(server.connected).toEqual([]);
    expect(sent).toEqual([]);
  });

  it("turns off Nagle's delay, so each small write goes at once", async () => {
    const server = await recording();
    const { give } = open({ [server.port]: server.address });
    give(2, { op: "connect", port: server.port });
    expect(sockets).toHaveLength(1);
    expect(sockets[0].setNoDelay.mock.calls).toEqual([[true]]);
  });

  it("carries the server's bytes in parts of at most 32 KiB, then ends the stream once", async () => {
    const size = 200 * 1024;
    const server = await recording((socket) => socket.end(Buffer.alloc(size, 7)));
    const { sent, give, data } = open({ [server.port]: server.address });
    give(2, { op: "connect", port: server.port });
    await until(() => sent.some((m) => m.end));
    expect(data()).toEqual(Buffer.alloc(size, 7));
    const parts = sent.filter((m) => m.header?.op === "data").map((m) => m.body.length);
    expect(Math.max(...parts)).toBe(32 * 1024);
    expect(sent.filter((m) => m.end)).toEqual([{ header: null, body: Buffer.alloc(0), stream: 2, end: true }]);
    expect(sent.at(-1).end).toBe(true);
    expect(sent.every((m) => m.stream === 2)).toBe(true);
  });

  it("ends the stream when the server cannot be reached", async () => {
    const gone = net.createServer();
    const port = await listen(gone);
    await new Promise((resolve) => gone.close(resolve));
    const { sent, give } = open({ [port]: `http://localhost:${port}` });
    give(2, { op: "connect", port });
    await until(() => sent.length > 0);
    expect(sent).toEqual([{ header: null, body: Buffer.alloc(0), stream: 2, end: true }]);
  });

  it("writes only the Mac's data to the server", async () => {
    const server = await recording();
    const { give } = open({ [server.port]: server.address });
    give(2, { op: "connect", port: server.port });
    give(2, { op: "ping" }, Buffer.from("x"));
    give(2, null);
    give(2, { op: "data" }, Buffer.from("y"));
    await until(() => server.got.length > 0);
    await wait(30);
    expect(server.got.join("")).toBe("y");
  });

  it("takes a whole window at once, but not a byte more", async () => {
    const server = await recording((socket) => socket.pause());
    const { give } = open({ [server.port]: server.address });
    give(2, { op: "connect", port: server.port });
    expect(() => give(2, { op: "data" }, Buffer.alloc(WINDOW))).not.toThrow();
    expect(() => give(2, { op: "data" }, Buffer.alloc(1))).toThrow(new Error("The Mac sent more than it may."));
  });

  it("says what the server has taken every 128 KiB, and lets the Mac send that much more", async () => {
    const server = await recording();
    const { give, taken } = open({ [server.port]: server.address });
    give(2, { op: "connect", port: server.port });
    const part = Buffer.alloc(32 * 1024);
    for (let i = 0; i < 3; i++) give(2, { op: "data" }, part);
    give(2, { op: "data" }, part.subarray(1));
    await wait(50);
    expect(taken()).toEqual([]);
    give(2, { op: "data" }, Buffer.alloc(1));
    await until(() => taken().length === 1);
    expect(taken()).toEqual([128 * 1024]);
    for (let round = 0; round < 5; round++) {
      for (let i = 0; i < 4; i++) give(2, { op: "data" }, part);
      await until(() => taken().length === round + 2);
    }
    expect(taken()).toEqual(Array(6).fill(128 * 1024));
  });

  it("closes the server's connection when the Mac ends the stream, and sends no end back", async () => {
    let closed = false;
    const server = await recording((socket) => socket.on("end", () => ((closed = true), socket.end())));
    const { sent, give } = open({ [server.port]: server.address });
    give(2, { op: "connect", port: server.port });
    await until(() => server.connected.length === 1);
    give(2, { op: "data" }, Buffer.from("bye"), true);
    await until(() => closed);
    await wait(50);
    expect(server.got.join("")).toBe("bye");
    expect(sent).toEqual([]);
    expect(() => give(2, { op: "data" }, Buffer.from("late"))).not.toThrow();
    expect(() => give(7, null, undefined, true)).not.toThrow();
  });

  it("closes every connection when the tunnel goes", async () => {
    let closed = 0;
    const server = await recording((socket) => socket.on("close", () => closed++));
    const { opened, give } = open({ [server.port]: server.address });
    give(2, { op: "connect", port: server.port });
    give(4, { op: "connect", port: server.port });
    await until(() => server.connected.length === 2);
    opened.closeAll();
    await until(() => closed === 2);
    give(2, { op: "data" }, Buffer.from("late"));
    await wait(30);
    expect(server.got).toEqual([]);
  });

  it("reaches an https server with a development certificate", async () => {
    const tls = createTlsServer(selfSigned(), (socket) => socket.end("secret"));
    const port = await listen(tls);
    const { sent, give, data } = open({ [port]: `https://localhost:${port}` });
    give(2, { op: "connect", port });
    await until(() => sent.some((m) => m.end));
    expect(data().toString()).toBe("secret");
    expect(sockets).toEqual([]);
  });
});
