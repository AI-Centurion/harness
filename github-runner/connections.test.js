import { createServer } from "node:net";
import { afterEach, describe, expect, it } from "vitest";
import { connections, WINDOW } from "./connections.js";

const closing = [];
afterEach(() => closing.splice(0).forEach((close) => close()));

// A server that hands each connection to `serve`, listed, and the messages the runner sends the Mac.
async function setUp(serve) {
  const server = createServer(serve);
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address();
  const sent = [];
  const tunnel = { send: (header, body, { stream, end }) => sent.push({ ...header, body: Buffer.from(body ?? []), stream, end }) };
  const open = connections((p) => (p === port ? `http://localhost:${port}` : undefined), () => tunnel);
  closing.push(() => (open.closeAll(), server.close()));
  const give = (stream, header, body = new Uint8Array(), end = false) => open.receive({ stream, message: header && { header, body }, end });
  const bytes = () => sent.reduce((n, m) => n + m.body.length, 0);
  return { port, sent, give, bytes };
}
const until = async (done) => {
  for (let i = 0; i < 200 && !done(); i++) await new Promise((resolve) => setTimeout(resolve, 10));
  expect(done()).toBe(true);
};

describe("a connection the Mac opens to a server", () => {
  it("carries bytes both ways until the server closes it", async () => {
    const { port, sent, give } = await setUp((socket) => socket.on("data", (d) => socket.end(`you said ${d}`)));
    give(2, { op: "connect", port });
    give(2, { op: "data" }, Buffer.from("hello"));
    await until(() => sent.some((m) => m.end));
    expect(sent[0].body.toString()).toBe("you said hello");
    expect(sent.every((m) => m.stream === 2)).toBe(true);
  });

  it("is refused for a port the runner does not list, and on the tunnel's own streams", async () => {
    const { port, sent, give } = await setUp(() => {});
    give(2, { op: "connect", port: port + 1 });
    expect(sent).toMatchObject([{ op: "refused", stream: 2, end: true }]);
    give(1, { op: "connect", port });
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(sent.length).toBe(1);
  });

  it("sends no byte past the window, which the Mac would close the tunnel for, and the rest once it may", async () => {
    const size = 4 * 1024 * 1024;
    const { port, sent, give, bytes } = await setUp((socket) => socket.write("odd", () => setTimeout(() => socket.end(Buffer.alloc(size - 3)), 20)));
    give(2, { op: "connect", port });
    await until(() => bytes() >= WINDOW);
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(bytes()).toBe(WINDOW);
    expect(sent.some((m) => m.end)).toBe(false);
    give(2, { op: "taken", bytes: size });
    await until(() => sent.some((m) => m.end));
    expect(bytes()).toBe(size);
  });

  it("tells the Mac what the server has taken", async () => {
    const { port, sent, give } = await setUp((socket) => socket.resume());
    give(2, { op: "connect", port });
    for (let i = 0; i < 40; i++) {
      give(2, { op: "data" }, Buffer.alloc(32 * 1024));
      await new Promise((resolve) => setTimeout(resolve, 2));
    }
    await until(() => sent.filter((m) => m.op === "taken").reduce((n, m) => n + m.bytes, 0) >= 1024 * 1024);
  });
});
