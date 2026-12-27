import { expect, test } from "vitest";
import worker from "./worker";

const ROOM = "a".repeat(43);
const files: string[] = [];
const ASSETS = { fetch: async (r: Request) => (files.push(new URL(r.url).pathname), new Response("file")) } as unknown as Fetcher;
const get = (path: string, env = {}) => worker.fetch(new Request(`https://pages.example${path}`), { ASSETS, OWNER_ROOM: ROOM, RELAY_ORIGIN: "https://relay.example", ...env });

test("the page asks for the relay it was deployed with, which no link can change", async () => {
  const answer = await get("/__harness/relay.json?origin=https://other.example");
  expect(await answer.json()).toEqual({ origin: "https://relay.example", room: ROOM });
});

test("without an owner's room there is no relay", async () => {
  expect((await get("/__harness/relay.json", { OWNER_ROOM: undefined })).status).toBe(404);
});

test("a server's own path is never answered here", async () => {
  files.length = 0;
  expect((await get("/index.html")).status).toBe(404);
  expect(files).toEqual([]);
});

test("the page around a server cannot be framed, and its service worker may answer the whole address", async () => {
  const open = await get("/__harness/open");
  expect(files.at(-1)).toBe("/__harness/open.html");
  expect(open.headers.get("Content-Security-Policy")).toBe("frame-ancestors 'none'");
  expect((await get("/__harness/sw.js")).headers.get("Service-Worker-Allowed")).toBe("/");
});
