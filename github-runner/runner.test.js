import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { claudeArguments, claudeEnvironment, transcriptPath } from "./claude.js";
import { CHUNK, runFiles } from "./files.js";
import { saveToken, setUpGit } from "./github.js";
import { keyPair, runPrivateKey } from "./key.js";

const folder = () => mkdtempSync(join(tmpdir(), "harness-runner-"));

describe("the run's key", () => {
  // The Mac's test makes the same one (src-tauri/src/remote/runner/tests.rs).
  it("is the one the Mac expects", async () => {
    const secret = Buffer.from("a secret set on the repository").toString("base64url");
    const { publicKey } = await keyPair(runPrivateKey(secret, "run-key"));
    const raw = await crypto.subtle.exportKey("raw", publicKey);
    expect(Buffer.from(raw).toString("base64url")).toBe("5tCg8UOapkyiZrOWvZNXEsCpZ6iCZnGoSdmvZFU1txQ");
  });
});

describe("the run's files", () => {
  it("takes the inbox and session file from where they end, and nothing else", () => {
    const at = folder();
    const files = runFiles(at, join(at, "projects", "session.jsonl"));
    files.append({ file: "transcript", at: 0 }, "earlier\n");
    files.append({ file: "inbox", at: 0 }, "first\n");
    expect(files.has()).toEqual({ inbox: 6, transcript: 8 });
    expect(() => files.append({ file: "inbox", at: 0 }, "first\n")).toThrow();
    expect(() => files.append({ file: "report", at: 0 }, "done")).toThrow();
    expect(readFileSync(files.paths.inbox, "utf8")).toBe("first\n");
  });

  it("sends what the Mac does not have, in pieces", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"));
    writeFileSync(files.paths.outbox, "x".repeat(CHUNK + 5));
    writeFileSync(files.paths.errors, "old new");
    const sent = [];
    const held = { outbox: 0, errors: 4, transcript: 0 };
    expect(files.sendNew(held, (header, body) => sent.push([header.file, header.at, body.length]))).toBe(true);
    expect(sent).toEqual([["outbox", 0, CHUNK], ["outbox", CHUNK, 5], ["errors", 4, 3]]);
    expect(files.heldAll(held)).toBe(true);
  });
});

describe("claude on the runner", () => {
  it("resumes a session, and keeps its session file where Harness looks", () => {
    const args = claudeArguments({ session: "s1", resume: true, agents: "{}" }, "/tmp/run/rules.md");
    expect(args.join(" ")).toContain("--resume s1");
    expect(args).not.toContain("--session-id");
    expect(transcriptPath("/home/runner/work/harness/harness", "s1")).toMatch(/projects\/-home-runner-work-harness-harness\/s1\.jsonl$/);
  });

  it("gets the variables Harness gives every agent, over the runner's own", () => {
    const launch = { environment: { CLAUDE_CODE_AUTO_COMPACT_WINDOW: "250000" } };
    const env = claudeEnvironment(launch, { PATH: "/bin", CLAUDE_CODE_AUTO_COMPACT_WINDOW: "1" });
    expect(env).toEqual({ PATH: "/bin", CLAUDE_CODE_AUTO_COMPACT_WINDOW: "250000" });
    expect(claudeEnvironment({}, { PATH: "/bin" })).toEqual({ PATH: "/bin" });
  });
});

describe("the run's GitHub login", () => {
  // Claude hides variables from its commands, so the login may not depend on one.
  it("is found by git and gh with nothing but HOME and PATH", () => {
    const home = folder();
    setUpGit(home, { name: "Ada", email: "ada@example.com" });
    saveToken(home, "first-token");
    saveToken(home, "newer-token");
    const env = { PATH: process.env.PATH, HOME: home, GIT_CONFIG_NOSYSTEM: "1", GIT_TERMINAL_PROMPT: "0" };
    const git = (args, input) => execFileSync("git", args, { cwd: home, env, input, encoding: "utf8" });
    expect(git(["credential", "fill"], "protocol=https\nhost=github.com\n\n")).toContain("password=newer-token");
    expect(git(["var", "GIT_COMMITTER_IDENT"])).toContain("Ada <ada@example.com>");
  });
});
