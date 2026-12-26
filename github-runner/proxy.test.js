// The prompt-trimming proxy on the runner, with stand-ins for harness-command and claude, and claude started without it
// when it cannot run.
import { spawn } from "node:child_process";
import { EventEmitter, once } from "node:events";
import { createServer as createHttpServer } from "node:http";
import { chmodSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { startClaudeThroughProxy } from "./claude.js";
import { runFiles } from "./files.js";
import { startProxy } from "./proxy.js";

// A port nothing listens on: on a Mac, the installed Harness's own proxy answers on the runner's.
async function freePort() {
  const server = createServer().listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = server.address();
  server.close();
  await once(server, "close");
  return port;
}

// A program at `folder`/`name` that runs `script` with node.
function program(folder, name, script) {
  const path = join(folder, name);
  writeFileSync(path, `#!${process.execPath}\n${script}`);
  chmodSync(path, 0o755);
  return path;
}

const temporaryFolder = () => mkdtempSync(join(tmpdir(), "harness-proxy-"));

// harness-command as the proxy: writes its arguments beside itself, then answers on its port until it is stopped, or
// for 10 seconds when a test leaves it running.
const PROXY = `const { writeFileSync } = require("node:fs");
writeFileSync(__filename + ".arguments", JSON.stringify(process.argv.slice(2)));
require("node:http").createServer((_, answer) => answer.end("build")).listen(Number(process.argv[4]), "127.0.0.1");
setTimeout(() => process.exit(), 10_000);`;

describe("the proxy", () => {
  it("runs on its port with the folder for the copies, and gives its URL once it answers", async () => {
    const binary = program(temporaryFolder(), "harness-command", PROXY);
    const port = await freePort();
    let proxy;
    const start = (...args) => (proxy = spawn(...args));
    expect(await startProxy({ trimPrompts: true }, binary, "/captures", { start, port })).toEqual({ url: `http://127.0.0.1:${port}` });
    expect(JSON.parse(readFileSync(`${binary}.arguments`, "utf8"))).toEqual(["proxy", "--port", String(port), "--captures", "/captures"]);
    proxy.kill();
  });

  it("is stopped when it does not answer in time", async () => {
    const binary = program(temporaryFolder(), "harness-command", "setTimeout(() => {}, 10_000);");
    expect(await startProxy({ trimPrompts: true }, binary, "/captures", { wait: 200, port: await freePort() })).toEqual({ why: "The proxy did not answer." });
  });

  it("does not run a binary that is not there", async () => {
    const start = () => {
      throw new Error("started");
    };
    expect(await startProxy({ trimPrompts: true }, join(temporaryFolder(), "harness-command"), "/captures", { start })).toEqual({ why: "The runner has no harness-command to run the proxy with." });
  });

  it("asks nothing of a proxy it has no time to wait for", async () => {
    // A proxy that would answer at once, and a stand-in for its process.
    const answering = createHttpServer((_, answer) => answer.end("build")).listen(0, "127.0.0.1");
    await once(answering, "listening");
    let killed = false;
    const start = () => Object.assign(new EventEmitter(), { kill: () => (killed = true) });
    const binary = program(temporaryFolder(), "harness-command", "");
    expect(await startProxy({ trimPrompts: true }, binary, "/captures", { start, wait: 0, port: answering.address().port })).toEqual({ why: "The proxy did not answer." });
    expect(killed).toBe(true);
    answering.close();
  });

  it("does not run when Trim prompts is off, or the Mac's Harness is too old to send the setting", async () => {
    expect(await startProxy({ trimPrompts: false }, "/bin/sh", "/captures")).toEqual({ why: "Trim prompts is off." });
    expect(await startProxy({}, "/bin/sh", "/captures")).toEqual({ why: "The Mac's Harness sends no Trim prompts setting." });
  });
});

describe("claude on a runner whose proxy runs", () => {
  it("sends its requests to the proxy, gets Harness's plugin and its rules, and records nothing", async () => {
    const folder = temporaryFolder();
    program(folder, "claude", `console.log(process.env.ANTHROPIC_BASE_URL ?? "the API", process.env.HARNESS_PROXY_BINARY ?? "no binary", process.argv.includes("--plugin-dir"));`);
    const binary = program(temporaryFolder(), "harness-command", PROXY);
    const port = await freePort();
    // A run folder inside one that is not there yet either.
    const { paths } = runFiles(join(folder, "runs", "run"), join(folder, "session.jsonl"));
    const env = { ...process.env, PATH: `${folder}:${process.env.PATH}`, HARNESS_PROXY_BINARY: binary };
    let proxy;
    const start = (...args) => (proxy = spawn(...args));
    const launch = { session: "s1", agents: "{}", rules: "the rules", trimPrompts: true, plugin: { "skills/a/SKILL.md": "a skill" } };
    const claude = await startClaudeThroughProxy(launch, paths, env, { start, port });
    await once(claude, "close");
    proxy.kill();
    expect(readFileSync(paths.outbox, "utf8")).toBe(`http://127.0.0.1:${port} no binary true\n`);
    expect(existsSync(paths.errors)).toBe(false);
    expect(readFileSync(join(folder, "runs", "run", "rules.md"), "utf8")).toBe("the rules");
    expect(readFileSync(join(folder, "runs", "run", "plugin", "skills", "a", "SKILL.md"), "utf8")).toBe("a skill");
  });

  it("keeps what claude writes to its errors", async () => {
    const folder = temporaryFolder();
    program(folder, "claude", `require("node:fs").closeSync(0); process.stderr.write("an error"); setTimeout(() => {}, 300);`);
    const { paths } = runFiles(join(folder, "run"), join(folder, "session.jsonl"));
    const claude = await startClaudeThroughProxy({ session: "s1", agents: "{}", rules: "", trimPrompts: false }, paths, { ...process.env, PATH: `${folder}:${process.env.PATH}` });
    // Writing to a claude that no longer reads fails quietly, without ending the runner.
    await new Promise((resolve) => setTimeout(resolve, 100));
    claude.stdin.write("a line\n");
    await once(claude, "close");
    expect(readFileSync(paths.errors, "utf8")).toBe("an error");
  });
});

describe("claude on a runner whose proxy cannot run", () => {
  // Starts a stand-in for claude, which prints the API address it was given; the output and errors kept for the Mac.
  async function run(launch, binary) {
    const folder = temporaryFolder();
    program(folder, "claude", `console.log(process.env.ANTHROPIC_BASE_URL ?? "the API", process.env.HARNESS_PROXY_BINARY ?? "no binary");`);
    // A folder that is not there yet, as when nothing has come from the Mac to put in it.
    const { paths } = runFiles(join(folder, "run"), join(folder, "session.jsonl"));
    const env = { ...process.env, PATH: `${folder}:${process.env.PATH}`, HARNESS_PROXY_BINARY: binary };
    delete env.ANTHROPIC_BASE_URL;
    const claude = await startClaudeThroughProxy({ session: "s1", agents: "{}", rules: "rules", ...launch }, paths, env, { port: await freePort() });
    await once(claude, "close");
    return { output: readFileSync(paths.outbox, "utf8"), errors: existsSync(paths.errors) ? readFileSync(paths.errors, "utf8") : "" };
  }

  const WITHOUT = "Harness: claude runs without the prompt-trimming proxy.";

  it("goes straight to the API and says the binary is missing", async () => {
    expect(await run({ trimPrompts: true }, undefined)).toEqual({ output: "the API no binary\n", errors: `${WITHOUT} The runner has no harness-command to run the proxy with.\n` });
  });

  it("goes straight to the API and says the proxy failed to start", async () => {
    const folder = temporaryFolder();
    const failing = program(folder, "failing", "process.exit(1);");
    const notAProgram = join(folder, "not-a-program");
    writeFileSync(notAProgram, "");
    for (const binary of [failing, notAProgram]) {
      expect(await run({ trimPrompts: true }, binary)).toEqual({ output: "the API no binary\n", errors: `${WITHOUT} The proxy ended as it started.\n` });
    }
  });

  it("records nothing when Trim prompts is off", async () => {
    expect(await run({ trimPrompts: false }, undefined)).toEqual({ output: "the API no binary\n", errors: "" });
  });
});
