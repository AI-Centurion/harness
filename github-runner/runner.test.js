import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { claudeArguments, claudeEnvironment, startClaudeThroughProxy, transcriptPath } from "./claude.js";
import { CHUNK, runFiles } from "./files.js";
import { wholeLines } from "./images.js";
import { saveToken, setUpGit } from "./github.js";
import { keyPair, runPrivateKey } from "./key.js";
import { describePage, pictureArguments } from "./screenshot.js";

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
    expect(files.has()).toEqual({ inbox: 6, transcript: 8, images: {} });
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

  it("sends both copies of the first request in one body, once they are there and small enough for the Mac", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"));
    const save = (copy, bytes) => writeFileSync(join(files.paths.captures, `s1.${copy}.json`), bytes);
    mkdirSync(files.paths.captures);
    expect(files.promptCopies("s1")).toBeNull();
    save("in", "before");
    expect(files.promptCopies("s1")).toBeNull();
    save("out", "after");
    expect(files.promptCopies("s1")).toEqual({ header: { op: "prompt", session: "s1", before: 6 }, body: Buffer.from("beforeafter") });
    expect(files.promptCopies("s2")).toBeNull();
    save("in", "x".repeat(4 * 1024 * 1024 + 1));
    expect(files.promptCopies("s1")).toBeNull();
  });

  it("sends copies of exactly the most the Mac takes, and none when the copy sent on is larger", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"));
    const save = (copy, bytes) => writeFileSync(join(files.paths.captures, `s1.${copy}.json`), bytes);
    const most = 4 * 1024 * 1024;
    mkdirSync(files.paths.captures);
    save("in", "i".repeat(most));
    save("out", "o".repeat(most));
    expect(files.promptCopies("s1")?.header).toEqual({ op: "prompt", session: "s1", before: most });
    expect(files.promptCopies("s1")?.body.length).toBe(2 * most);
    save("in", "before");
    save("out", "o".repeat(most + 1));
    expect(files.promptCopies("s1")).toBeNull();
  });

  it("keeps the copies outside the run's folder, beside it", () => {
    expect(runFiles("/tmp/run-1", "/tmp/session.jsonl").paths.captures).toBe("/tmp/run-1-prompt-captures");
  });

  it("sends at most 20 pieces at once, and says when it has sent everything", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"));
    const held = { outbox: 0, errors: 0, transcript: 0 };
    const sent = [];
    const send = (header) => sent.push(header.at);
    writeFileSync(files.paths.outbox, Buffer.alloc(CHUNK * 21));
    expect(files.sendNew(held, send)).toBe(false);
    expect(sent).toHaveLength(20);
    expect(files.sendNew(held, send)).toBe(true);
    expect(sent).toHaveLength(21);
    writeFileSync(files.paths.outbox, Buffer.alloc(CHUNK * 41));
    expect(files.sendNew(held, send)).toBe(false);
    expect(sent).toHaveLength(41);
    expect(files.sendNew(held, send)).toBe(true);
    expect(sent).toHaveLength(41);
  });

  it("gives the report only once it holds something", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"));
    expect(files.report()).toBeNull();
    writeFileSync(files.paths.report, "");
    expect(files.report()).toBeNull();
    writeFileSync(files.paths.report, "# Done");
    expect(files.report()).toEqual(Buffer.from("# Done"));
  });
});

describe("the images the Mac sends", () => {
  const mac = "/Users/ada/Library/Application Support/dev.harness.desktop/attachments";
  const line = (text) => `${JSON.stringify({ type: "user", message: { role: "user", content: text } })}\n`;
  const given = (files, text) => JSON.parse(files.withRunnerPaths(line(text))).message.content;

  it("gives claude the runner's path to an image attached to a task", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"), mac);
    files.append({ file: "image", name: "a1.png", at: 0 }, "image");
    expect(given(files, `Images that come with it; Read each one:\n- ${mac}/a1.png\n`)).toBe(`Images that come with it; Read each one:\n- ${join(at, "images", "a1.png")}\n`);
    expect(readFileSync(join(at, "images", "a1.png"), "utf8")).toBe("image");
  });

  it("gives claude the runner's path to an image pasted while it runs, a whole line at a time", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"), mac);
    files.append({ file: "image", name: "b2.png", at: 0 }, "image");
    const written = [];
    const give = wholeLines(files.withRunnerPaths, (bytes) => written.push(bytes.toString()));
    const inbox = Buffer.from(line("first") + line(`Look:\n${mac}/b2.png`));
    // The Mac's messages end partway through the path.
    const cut = inbox.indexOf("b2.png");
    give(inbox.subarray(0, cut));
    give(inbox.subarray(cut));
    expect(written.join("")).toBe(line("first") + line(`Look:\n${join(at, "images", "b2.png")}`));
  });

  it("carries on from the part of an image it has", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"), mac);
    files.append({ file: "image", name: "c3.png", at: 0 }, "x".repeat(CHUNK));
    expect(files.has().images).toEqual({ "c3.png": CHUNK });
    expect(() => files.append({ file: "image", name: "c3.png", at: 0 }, "x")).toThrow();
    files.append({ file: "image", name: "c3.png", at: CHUNK }, "end");
    expect(files.has().images).toEqual({ "c3.png": CHUNK + 3 });
  });

  it("refuses an image whose name is not a plain file name", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"), mac);
    for (const name of ["../report.md", "a/b.png", "a..png", "a.b.png", ".png", "", undefined]) {
      expect(() => files.append({ file: "image", name, at: 0 }, "x"), String(name)).toThrow();
    }
    expect(files.has().images).toEqual({});
  });

  it("tells claude which image could not be sent and why, and leaves the rest of the message", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"), mac);
    files.imageFailed({ name: "d4.png", reason: "It is no longer on the Mac." });
    expect(given(files, `See ${mac}/d4.png and ${mac}/e5.png, not ${mac}/../x.png or /tmp/f6.png.`)).toBe(
      `See [Image d4.png could not be sent: It is no longer on the Mac.] and [Image e5.png did not arrive from the Mac.], not ${mac}/../x.png or /tmp/f6.png.`,
    );
  });

  it("ignores a failed image whose name is not a plain file name", () => {
    const at = folder();
    const files = runFiles(at, join(at, "session.jsonl"), mac);
    files.imageFailed({ name: "a.b.png", reason: "Gone." });
    expect(given(files, `See ${mac}/a.b.png.`)).toBe(`See ${mac}/a.b.png.`);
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

  it("sends its requests to the proxy when there is one, over any address the runner set", () => {
    const env = claudeEnvironment({ environment: { A: "1" } }, { PATH: "/bin", ANTHROPIC_BASE_URL: "https://elsewhere" }, "http://127.0.0.1:47817");
    expect(env).toEqual({ PATH: "/bin", A: "1", ANTHROPIC_BASE_URL: "http://127.0.0.1:47817" });
    expect(claudeEnvironment({}, { PATH: "/bin" }, undefined)).toEqual({ PATH: "/bin" });
  });
});

describe("Harness's plugin on the runner", () => {
  // A `claude` that only ends, so starting it writes the run's files and runs nothing else.
  const start = async (launch) => {
    const bin = folder();
    writeFileSync(join(bin, "claude"), "#!/bin/sh\nexit 0\n");
    chmodSync(join(bin, "claude"), 0o755);
    const run = join(folder(), "run");
    const paths = { report: join(run, "report.md"), outbox: join(run, "outbox"), errors: join(run, "errors") };
    const claude = await startClaudeThroughProxy({ rules: "the rules", agents: "{}", session: "s1", ...launch }, paths, { PATH: `${bin}:/usr/bin:/bin` });
    return new Promise((resolve) => claude.on("close", () => resolve(run)));
  };

  it("writes each file the Mac sent, in folders made as needed, beside the rules", async () => {
    const run = await start({ plugin: { "skills/deklonk/SKILL.md": "the skill", ".claude-plugin/plugin.json": "{}", "top.txt": "top" } });
    expect(readFileSync(join(run, "rules.md"), "utf8")).toBe("the rules");
    expect(readFileSync(join(run, "plugin", "skills/deklonk/SKILL.md"), "utf8")).toBe("the skill");
    expect(readFileSync(join(run, "plugin", ".claude-plugin/plugin.json"), "utf8")).toBe("{}");
    expect(readFileSync(join(run, "plugin", "top.txt"), "utf8")).toBe("top");
    expect(readdirSync(join(run, "plugin")).sort()).toEqual([".claude-plugin", "skills", "top.txt"]);
  });

  it("writes no plugin when the Mac sent none", async () => {
    const run = await start({});
    expect(readdirSync(run)).toEqual(["rules.md"]);
  });
});

describe("harness-command run-on-github on the runner", () => {
  const runOnGithub = (...args) => {
    const { status, stdout, stderr } = spawnSync("sh", [join(import.meta.dirname, "bin", "harness-command"), "run-on-github", ...args], { encoding: "utf8" });
    return { status, stdout, stderr };
  };
  const NOT_STARTED = "No workflow was started: you are on a GitHub runner already. Run these commands yourself, on this runner:\n";

  it("lists each command as given for claude to run itself, and runs none", () => {
    const marker = join(folder(), "ran");
    const answer = runOnGithub("npm run e2e:update", `touch ${marker}`, "echo '%s\\n' $(id)");
    expect(answer).toEqual({ status: 0, stdout: `${NOT_STARTED}  npm run e2e:update\n  touch ${marker}\n  echo '%s\\n' $(id)\n`, stderr: "" });
    expect(existsSync(marker)).toBe(false);
  });

  it("does not list the pull request's number as a command", () => {
    const answer = runOnGithub("--pull-request", "41", "/harness:deklonk changed functions");
    expect(answer).toEqual({ status: 0, stdout: `${NOT_STARTED}  /harness:deklonk changed functions\n`, stderr: "" });
  });

  it("fails with its usage when given no command", () => {
    for (const args of [[], ["--pull-request"], ["--pull-request", "41"]]) {
      const { status, stdout, stderr } = runOnGithub(...args);
      expect({ status, stdout }, args.join(" ")).toEqual({ status: 1, stdout: "" });
      expect(stderr).toContain("Usage: harness-command run-on-github");
    }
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

describe("harness-command on the runner", () => {
  const url = "http://localhost:4173/mock.html";
  const command = join(import.meta.dirname, "bin/harness-command");
  const refusal = (...args) => {
    try {
      execFileSync(command, args, { encoding: "utf8", stdio: "pipe" });
    } catch (error) {
      return error.stderr;
    }
  };

  it("reads a screenshot's arguments in any order, and saves in the worker's folder", () => {
    expect(pictureArguments([url, "a.png"], "/work")).toEqual([url, "/work/a.png", "desktop"]);
    expect(pictureArguments(["--phone", url, "--click", "Merge", "/tmp/a.jpg"], "/work")).toEqual([url, "/tmp/a.jpg", "phone", "Merge"]);
  });

  it.each([[[url]], [["page.html", "a.png"]], [[url, "a.txt"]], [[url, "a.png", "--wide"]], [[url, "a.png", "b.png"]]])("refuses a screenshot of %j", (args) => {
    expect(() => pictureArguments(args, "/work")).toThrow("Usage: harness-command screenshot");
  });

  it("tells the page's title, an error status and its console errors, or the step that failed", () => {
    expect(describePage({ status: 200, title: "Harness", consoleErrors: [] }, "/a.png")).toBe("Saved /a.png\nPage: Harness\nNo console errors.");
    expect(describePage({ status: 404, title: "", consoleErrors: ["x"] }, "/a.png")).toBe(
      "Saved /a.png\nPage: (no title)\nThe server answered with status 404, so this may be an error page.\nConsole errors (1):\n- x",
    );
    expect(() => describePage({ failed: "load", error: "refused" }, "/a.png")).toThrow('The screenshot failed at step "load": refused');
    expect(describePage({ status: 400, title: "Bad", consoleErrors: [] }, "/a.png")).toContain("status 400, so this may be an error page.");
    expect(describePage({ status: 399, title: "Moved", consoleErrors: [] }, "/a.png")).not.toContain("error page");
  });

  it("prints a help with a message for every command it runs", () => {
    const help = execFileSync(command, ["--help"], { encoding: "utf8" });
    for (const name of ["worktree", "run-on-github", "server", "screenshot", "publish-images", "automerge stop", "item open-boxes", "item tick", "comment reply", "timer finding", "coverage"]) expect(help).toMatch(new RegExp(`\\n  ${name}.*\\n      \\S`));
    for (const args of [["-h"], []]) expect(execFileSync(command, args, { encoding: "utf8" })).toBe(help);
  });

  it("hands screenshot, publish-images, coverage and comment reply to their programs, and refuses the rest", () => {
    expect(refusal("screenshot")).toContain("Usage: harness-command screenshot");
    expect(refusal("publish-images")).toContain("Usage: harness-command publish-images");
    expect(refusal("coverage", "--all")).toContain("Usage: harness-command coverage");
    expect(refusal("comment", "reply")).toContain("Usage: harness-command comment reply");
    expect(refusal("comment", "edit")).toContain("harness-command comment edit is not available on a GitHub runner.");
    expect(refusal("queue", "add")).toContain("harness-command queue is not available on a GitHub runner.");
  });
});
