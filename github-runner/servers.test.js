import { execFile, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, openSync, realpathSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { afterEach, describe, expect, it } from "vitest";
import { parse } from "./server-command.js";
import { sandboxed } from "./server-sandbox.js";
import { readAddress, runnerServers, startSandboxed, withoutSecrets } from "./servers.js";

const command = join(import.meta.dirname, "bin/harness-command");
const stopping = [];
afterEach(() => stopping.splice(0).forEach((stop) => stop()));

const freePort = () => new Promise((resolve) => {
  const server = createServer().listen(0, "127.0.0.1", () => {
    const { port } = server.address();
    server.close(() => resolve(port));
  });
});

// A run whose servers start without the sandbox, which is Linux's, and the command Claude runs there.
function setUp() {
  const folder = mkdtempSync(join(tmpdir(), "harness-servers-"));
  const start = (text, log) => {
    const child = spawn("bash", ["-c", `exec ${text}`], { stdio: ["ignore", openSync(log, "w"), "ignore"] });
    stopping.push(() => child.kill("SIGKILL"));
    return child;
  };
  const servers = runnerServers(folder, start);
  const looking = setInterval(servers.takeRequests, 20);
  stopping.push(() => clearInterval(looking));
  const env = { PATH: process.env.PATH, WORKER_REPORT_FILE: join(folder, "report.md") };
  const run = (...args) => promisify(execFile)(command, ["server", ...args], { env }).then((r) => r.stdout, (e) => Promise.reject(new Error(e.stderr)));
  return { servers, run };
}
const serving = (port) => `node -e "require('http').createServer((q, s) => s.end('hi')).listen(${port})"`;

describe("harness-command server on a runner", () => {
  it("starts a server for the user, waits for it, lists it, and stops it", async () => {
    const { servers, run } = setUp();
    const port = await freePort();
    expect(await run("--user-facing", "--wait", "web", `http://localhost:${port}/app?x=1`, serving(port))).toContain("It answers now.");
    expect(servers.listed()).toEqual([{ name: "web", address: `http://localhost:${port}`, path: "/app?x=1", running: true }]);
    expect(servers.addressOf(port)).toBe(`http://localhost:${port}`);
    expect(await run("stop", "web")).toContain("Stopped web.");
    expect(servers.listed()).toEqual([]);
    expect(servers.addressOf(port)).toBeUndefined();
    await expect(run("stop", "web")).rejects.toThrow("This runner has no servers.");
  });

  it("keeps a server that is Claude's own from the Mac", async () => {
    const { servers, run } = setUp();
    const port = await freePort();
    await run("--wait", "tests", `http://localhost:${port}`, serving(port));
    expect(servers.listed()).toEqual([]);
    expect(servers.addressOf(port)).toBeUndefined();
  });

  it("says what the log shows when the server ends before it answers, and lists it as stopped", async () => {
    const { servers, run } = setUp();
    const port = await freePort();
    await expect(run("--user-facing", "--wait", "web", `http://localhost:${port}`, `node -e "console.log('no config')"`)).rejects.toThrow("no config");
    expect(servers.listed()).toMatchObject([{ name: "web", running: false }]);
    expect(servers.addressOf(port)).toBeUndefined();
  });

  it("refuses what the Mac refuses, and what a runner cannot do", async () => {
    const { run } = setUp();
    await expect(run("web", "http://localhost:3000")).rejects.toThrow("Usage");
    await expect(run("../web", "http://localhost:3000", "true")).rejects.toThrow("no server name");
    await expect(run("web", "http://example.com", "true")).rejects.toThrow("not on this runner");
    expect(() => parse(["--database", "preview_x", "web", "http://localhost:1", "true"])).toThrow("--database");
  });
});

describe("a runner's server", () => {
  it("has one address however it is written", () => {
    for (const url of ["http://127.0.0.1:5173/", "http://0.0.0.0:5173", "http://[::1]:5173/"]) {
      expect(readAddress(url)).toEqual({ address: "http://localhost:5173", port: 5173, path: "/" });
    }
  });

  it("is not given the run's logins", () => {
    const env = { PATH: "/bin", CLAUDE_CODE_OAUTH_TOKEN: "t", MAC_KEY: "k", RUN_KEY_FILE: "f", ROOM: "r", ACTIONS_RUNTIME_URL: "u" };
    expect(withoutSecrets(env)).toEqual({ PATH: "/bin" });
  });

  it("may write to the checkout, but not to the commands git runs for it", () => {
    const text = sandboxed("npm run dev", "/none", "/work/app").join(" ");
    expect(text).toContain("--ro-bind / /");
    expect(text.indexOf("--bind /work/app /work/app")).toBeLessThan(text.indexOf("--ro-bind-try /work/app/.git/hooks"));
    expect(text).toMatch(/-- bash -c npm run dev$/);
  });

  it("starts in the sandbox with its output going to its log", async () => {
    const log = join(mkdtempSync(join(tmpdir(), "harness-sandboxed-")), "web.log");
    const child = startSandboxed("true", log);
    // Where the sandbox is not installed, as on a Mac, the child fails to start, after its log was opened all the same.
    await new Promise((resolve) => child.on("error", resolve).on("close", resolve));
    expect(existsSync(log)).toBe(true);
    expect(child.spawnargs[0]).toBe("bwrap");
  });

  it("cannot read the logins in the home folder, also where Claude's sandbox left a file for a missing folder", () => {
    const home = realpathSync(mkdtempSync(join(tmpdir(), "home-")));
    mkdirSync(join(home, ".claude"));
    writeFileSync(join(home, ".ssh"), "");
    const text = sandboxed("true", home, "/work/app").join(" ");
    expect(text).toContain(`--tmpfs ${home}/.claude --ro-bind /dev/null ${home}/.ssh --chdir`);
  });
});
