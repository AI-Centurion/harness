import { expect, test, vi } from "vitest";
import { CookieJar } from "./cookies.js";
import { carry } from "./requests.js";

const WINDOW = 512 * 1024;

// Carries `request` over a stream these tests play the Mac's side of.
async function carried(request) {
  const stream = { sent: [], send: (header, body) => stream.sent.push({ ...header, bytes: body?.length }), end: vi.fn() };
  const mac = { stream: async (header, onMessage, onEnd) => (Object.assign(stream, { header, onMessage, onEnd }), stream) };
  const port = { posted: [], postMessage: (m) => port.posted.push(m) };
  const cookies = new CookieJar([{ name: "sid", value: "1", path: "/", expires: null, httpOnly: true }]);
  await carry(mac, cookies, { method: "GET", path: "/a", headers: [], body: null, navigates: false, sendsCookies: true, ...request }, port);
  return { stream, port, cookies };
}
const sizes = (stream) => stream.sent.reduce((sum, { bytes }) => sum + (bytes ?? 0), 0);

test("an answer goes to the worker as its head, its parts and its end", async () => {
  const { stream, port, cookies } = await carried({});
  const part = new Uint8Array([1, 2]);
  stream.onMessage({ status: 200, headers: [["set-cookie", "new=2; Path=/"]] }, new Uint8Array());
  stream.onMessage({}, part);
  stream.onEnd();
  expect(port.posted).toEqual([{ status: 200, headers: [] }, { bytes: part }, { end: true }]);
  expect(cookies.header("/")).toBe("sid=1; new=2");
});

test("a request carries the server's cookies unless the page asked for none", async () => {
  const cookie = ({ stream }) => stream.header.headers.find(([name]) => name === "cookie")?.[1];
  expect(cookie(await carried({}))).toBe("sid=1");
  expect(cookie(await carried({ sendsCookies: false }))).toBeUndefined();
});

test("a refusal, and a stream that ended before any answer, are errors", async () => {
  const refused = await carried({});
  refused.stream.onMessage({ error: "No such server." });
  refused.stream.onEnd();
  expect(refused.port.posted).toEqual([{ error: "No such server." }]);
  const lost = await carried({});
  lost.stream.onEnd();
  expect(lost.port.posted).toEqual([{ error: "Your Mac could not be reached." }]);
});

test("an upload waits once a window of it is on its way", async () => {
  const { stream } = await carried({ method: "POST", body: new ArrayBuffer(WINDOW + 10) });
  expect(stream.header).toMatchObject({ body: true, headers: expect.arrayContaining([["content-length", String(WINDOW + 10)]]) });
  expect(sizes(stream)).toBe(WINDOW);
  expect(stream.sent.some((s) => s.last)).toBe(false);
  stream.onMessage({ taken: 32 * 1024 });
  expect(sizes(stream)).toBe(WINDOW + 10);
  expect(stream.sent.at(-1).last).toBe(true);
});

test("an empty upload still says it is whole", async () => {
  const { stream } = await carried({ method: "POST", body: new ArrayBuffer(0) });
  expect(stream.sent).toEqual([{ last: true, bytes: undefined }]);
});

test("the browser's own pace and its cancelling reach the Mac", async () => {
  const { stream, port } = await carried({});
  port.onmessage({ data: { taken: 5 } });
  expect(stream.sent).toEqual([{ taken: 5, bytes: undefined }]);
  port.onmessage({ data: { cancel: true } });
  expect(stream.end).toHaveBeenCalledOnce();
  stream.onEnd();
  expect(port.posted).toEqual([]);
});
