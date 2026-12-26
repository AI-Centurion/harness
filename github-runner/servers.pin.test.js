import { EventEmitter } from "node:events";
import { existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { readAddress, REQUESTS, runnerServers } from "./servers.js";

const closing = [];
afterEach(() => {
  vi.useRealTimers();
  closing.splice(0).forEach((close) => close());
});

// A process that ends when told to, unless `stubborn`, which only SIGKILL ends.
function fakeProcess({ stubborn = false } = {}) {
  const child = new EventEmitter();
  child.kill = vi.fn((signal) => {
    if (signal === "SIGKILL" || !stubborn) child.emit("close");
  });
  return child;
}

function setUp(options) {
  const folder = mkdtempSync(join(tmpdir(), "harness-servers-pin-"));
  const started = [];
  const start = vi.fn((command, log) => {
    const child = fakeProcess(options);
    started.push({ command, log, child });
    return child;
  });
  const servers = runnerServers(folder, start);
  let count = 0;
  // Leaves a request as `harness-command server` does, and reads the answer this process writes.
  const ask = async (request) => {
    const name = `r${count++}`;
    writeFileSync(join(folder, REQUESTS, `${name}.request`), typeof request === "string" ? request : JSON.stringify(request));
    servers.takeRequests();
    const answer = join(folder, REQUESTS, `${name}.answer`);
    await vi.waitFor(() => expect(existsSync(answer)).toBe(true));
    return JSON.parse(readFileSync(answer, "utf8"));
  };
  return { folder, servers, start, started, ask };
}

const web = (over = {}) => ({ name: "web", url: "http://localhost:5000/", command: "npm run dev", userFacing: true, ...over });

describe("a runner's server address", () => {
  it("keeps the scheme, fills in the default port, and keeps the path, query and fragment", () => {
    expect(readAddress("https://localhost/a/b?x=1#top")).toEqual({ address: "https://localhost:443", port: 443, path: "/a/b?x=1#top" });
    expect(readAddress("http://localhost")).toEqual({ address: "http://localhost:80", port: 80, path: "/" });
    expect(readAddress("https://127.0.0.1:8443/")).toEqual({ address: "https://localhost:8443", port: 8443, path: "/" });
  });

  it("refuses what is no http or https address", () => {
    expect(() => readAddress("not a url")).toThrow(new Error("not a url is not an http or https address."));
    expect(() => readAddress("ftp://localhost:21")).toThrow(new Error("ftp://localhost:21 is not an http or https address."));
    expect(() => readAddress("xhttp://localhost:21")).toThrow("is not an http or https address.");
    expect(() => readAddress("httpsx://localhost:21")).toThrow("is not an http or https address.");
  });

  it("refuses an address on another machine", () => {
    expect(() => readAddress("http://example.com:3000")).toThrow(new Error("http://example.com:3000 is not on this runner: use http://localhost:<port>."));
  });
});

describe("a runner's servers", () => {
  it("starts a server in a log file of its own and says how to stop it", async () => {
    const { folder, servers, started, ask } = setUp();
    const log = join(folder, "server-web.log");
    expect(await ask(web())).toEqual({
      said: `web runs at http://localhost:5000/ on this runner, from this folder, so it sees your edits. The user opens it from the project's row, on the Mac or the phone, until you stop it or this runner ends. To stop it, run \`harness-command server stop web\`. Its output goes to ${log}.`,
    });
    expect(started).toEqual([{ command: "npm run dev", log, child: expect.anything() }]);
    expect(servers.listed()).toEqual([{ name: "web", address: "http://localhost:5000", path: "/", running: true }]);
    expect(servers.addressOf(5000)).toBe("http://localhost:5000");
    expect(readdirSync(join(folder, REQUESTS))).toEqual(["r0.answer"]);
  });

  it("keeps Claude's own server from the Mac", async () => {
    const { folder, servers, ask } = setUp();
    const { said } = await ask(web({ name: "tests", userFacing: undefined }));
    expect(said).toBe(`tests runs at http://localhost:5000/ on this runner, from this folder, so it sees your edits. It is yours alone: the user does not see it, and it ends with this runner. To stop it, run \`harness-command server stop tests\`. Its output goes to ${join(folder, "server-tests.log")}.`);
    expect(servers.listed()).toEqual([]);
    expect(servers.addressOf(5000)).toBeUndefined();
  });

  it("waits for a server that answers", async () => {
    const { servers, ask } = setUp();
    const page = createServer((q, s) => s.end("hi")).listen(0, "127.0.0.1");
    closing.push(() => page.close());
    await new Promise((resolve) => page.once("listening", resolve));
    const { port } = page.address();
    const { said } = await ask(web({ url: `http://localhost:${port}/`, wait: true }));
    expect(said).toMatch(/ It answers now\.$/);
    expect(servers.addressOf(port)).toBe(`http://localhost:${port}`);
  });

  it("refuses a name, command or address it cannot use", async () => {
    const { ask, start } = setUp();
    const noName = (name) => ({ failed: `"${name}" is no server name: use up to 64 letters, digits, dots, dashes and underscores, not starting with a dot.` });
    expect(await ask(web({ name: ".web" }))).toEqual(noName(".web"));
    expect(await ask(web({ name: "a".repeat(65) }))).toEqual(noName("a".repeat(65)));
    expect(await ask(web({ name: "a b" }))).toEqual(noName("a b"));
    expect(await ask(web({ name: "x/web" }))).toEqual(noName("x/web"));
    expect(await ask(web({ name: "web\n" }))).toEqual(noName("web\n"));
    expect(await ask(web({ name: "A.b_c-9" + "z".repeat(57) }))).toHaveProperty("said");
    expect(await ask(web({ command: undefined }))).toEqual({ failed: "The command is empty." });
    expect(await ask(web({ command: "  " }))).toEqual({ failed: "The command is empty." });
    expect(await ask(web({ url: "http://example.com" }))).toEqual({ failed: "http://example.com is not on this runner: use http://localhost:<port>." });
    expect(await ask("{not json")).toHaveProperty("failed", expect.stringContaining("JSON"));
    expect(start).toHaveBeenCalledTimes(1);
  });

  it("refuses a port another running server uses, and reuses one a server left", async () => {
    const { servers, started, ask } = setUp();
    await ask(web({ name: "a" }));
    expect(await ask(web({ name: "b", url: "http://127.0.0.1:5000" }))).toEqual({ failed: "a already uses port 5000. Give b another." });
    expect(await ask(web({ name: "c", url: "http://localhost:5001" }))).toHaveProperty("said");
    started[0].child.emit("error", new Error("gone"));
    await vi.waitFor(() => expect(servers.listed()).toContainEqual({ name: "a", address: "http://localhost:5000", path: "/", running: false }));
    expect(servers.addressOf(5000)).toBeUndefined();
    expect(await ask(web({ name: "b" }))).toHaveProperty("said");
    expect(servers.addressOf(5000)).toBe("http://localhost:5000");
  });

  it("starts a server again under its name, after stopping the one before", async () => {
    const { servers, started, ask } = setUp();
    await ask(web());
    expect(await ask(web({ command: "npm start" }))).toHaveProperty("said");
    expect(started[0].child.kill.mock.calls).toEqual([["SIGTERM"]]);
    expect(started.map((s) => s.command)).toEqual(["npm run dev", "npm start"]);
    expect(servers.listed()).toEqual([{ name: "web", address: "http://localhost:5000", path: "/", running: true }]);
  });

  it("stops a server by name, or says which ones there are", async () => {
    const { servers, started, ask } = setUp();
    await ask(web({ name: "a" }));
    await ask(web({ name: "b", url: "http://localhost:5001" }));
    expect(await ask({ stop: "c" })).toEqual({ failed: "No server is called c. This runner's servers: a, b." });
    expect(await ask({ stop: "a" })).toEqual({ said: "Stopped a." });
    expect(started[0].child.kill.mock.calls).toEqual([["SIGTERM"]]);
    expect(started[1].child.kill).not.toHaveBeenCalled();
    expect(servers.listed().map((s) => s.name)).toEqual(["b"]);
    expect(await ask({ stop: "a" })).toEqual({ failed: "No server is called a. This runner's servers: b." });
  });

  it("stops the user's servers at a port, and kills one that will not stop after three seconds", async () => {
    const { servers, started, ask } = setUp({ stubborn: true });
    await ask(web({ name: "mine", userFacing: false }));
    started[0].child.emit("close");
    await ask(web({ name: "a" }));
    await ask(web({ name: "b", url: "http://localhost:5001" }));
    vi.useFakeTimers();
    let stopped = false;
    const stopping = servers.stopAt(5000).then(() => (stopped = true));
    await vi.advanceTimersByTimeAsync(2999);
    expect(started[1].child.kill.mock.calls).toEqual([["SIGTERM"]]);
    expect(stopped).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    await stopping;
    expect(started[1].child.kill.mock.calls).toEqual([["SIGTERM"], ["SIGKILL"]]);
    expect(started[0].child.kill).not.toHaveBeenCalled();
    expect(started[2].child.kill).not.toHaveBeenCalled();
    expect(servers.listed().map((s) => s.name)).toEqual(["b"]);
  });

  it("does not kill a server that stopped in time", async () => {
    const { servers, started, ask } = setUp();
    await ask(web());
    vi.useFakeTimers();
    await servers.stopAt(5000);
    await vi.advanceTimersByTimeAsync(5000);
    expect(started[0].child.kill.mock.calls).toEqual([["SIGTERM"]]);
  });
});
