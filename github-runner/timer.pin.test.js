// Pins the timer's run in this process, where coverage sees it: timer.js and timer-command.js run when imported.
import { EventEmitter } from "node:events";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { takeRequests } from "./requests.js";
import { githubApi, timerIssues } from "./timer-issues.js";
import { parse } from "./timer-command.js";
import { promptPath } from "./timer-prompt.js";
import { refuseSecrets } from "./timer-secrets.js";
import { runTurn } from "./timer-turn.js";

const newFolder = () => mkdtempSync(join(tmpdir(), "harness-timer-pin-"));

const saved = { env: process.env, argv: process.argv, cwd: process.cwd() };
let printed;
beforeEach(() => {
  vi.resetModules();
  process.env = { ...saved.env };
  printed = { log: [], error: [] };
  vi.spyOn(console, "log").mockImplementation((line) => printed.log.push(line));
  vi.spyOn(console, "error").mockImplementation((line) => printed.error.push(line));
});
afterEach(() => {
  process.env = saved.env;
  process.argv = saved.argv;
  process.chdir(saved.cwd);
  process.exitCode = undefined;
  vi.restoreAllMocks();
});

describe("a timer's prompt", () => {
  it("is the timer's file in .github/claude-timers", () => {
    expect(promptPath("3")).toBe(".github/claude-timers/3.md");
  });
});

describe("a timer's input, pinned", () => {
  it("takes issue number 1, and names the argument that is no issue's number", () => {
    expect(parse(["close", "1", "f"], () => "text")).toEqual({ verb: "close", issue: 1, text: "text" });
    expect(() => parse(["comment", "#0", "f"], () => "text")).toThrow(new Error("#0 is not an issue's number."));
  });

  it("refuses a secret's line of eight characters, the shortest it checks", () => {
    expect(() => refuseSecrets("the key is 12345678.", ["12345678"])).toThrow("holds a secret's value");
    expect(() => refuseSecrets("the key is 1234567.", ["1234567"])).not.toThrow();
  });
});

describe("GitHub's API for a timer", () => {
  it("sends a body as JSON with the token, and none without one", async () => {
    const asked = [];
    const send = async (url, options) => (asked.push([url, options]), { ok: true, json: async () => ({ done: true }) });
    const api = githubApi({ repository: "o/r", token: "t", apiUrl: "http://api" }, send);
    expect(await api("POST", "/issues", { title: "x" })).toEqual({ done: true });
    await api("GET", "/issues/1");
    expect(asked).toEqual([
      ["http://api/repos/o/r/issues", { method: "POST", headers: { accept: "application/vnd.github+json", authorization: "Bearer t" }, body: '{"title":"x"}' }],
      ["http://api/repos/o/r/issues/1", { method: "GET", headers: { accept: "application/vnd.github+json", authorization: "Bearer t" }, body: undefined }],
    ]);
  });

  it("keeps GitHub's status on the error it throws", async () => {
    const refused = githubApi({ repository: "o/r", token: "t" }, async () => ({ ok: false, status: 500 }));
    await expect(refused("GET", "/labels/x")).rejects.toMatchObject({ message: "GitHub answered 500 to GET /labels/x.", status: 500 });
  });
});

describe("a timer's issues, pinned", () => {
  const bot = { user: { login: "github-actions[bot]" }, author_association: "NONE", created_at: "2026-12-01T10:00:00Z" };
  const issue = (number, over) => ({ ...bot, number, title: "Disk is full", body: "91%", state: "open", labels: [{ name: "harness-timer-3" }], comments: 0, ...over });

  it("opens no issue when GitHub fails to say whether the label exists", async () => {
    const asked = [];
    const api = async (method, path) => {
      asked.push([method, path]);
      throw Object.assign(new Error("GitHub answered 500."), { status: 500 });
    };
    await expect(timerIssues(api, { timer: "3", runUrl: "u", secrets: [] }).finding({ text: "Disk" })).rejects.toThrow("GitHub answered 500.");
    expect(asked).toEqual([["GET", "/labels/harness-timer-3"]]);
  });

  it("gives each open issue its details, empty text for an issue without a body, and trusted comments as the latest five", async () => {
    const said = (n, over) => ({ ...bot, user: { login: `user${n}` }, author_association: "MEMBER", created_at: `t${n}`, body: `c${n}`, ...over });
    const comments = [1, 2, 3, 4, 5, 6].map((n) => said(n)).concat([said(7, { author_association: "CONTRIBUTOR" }), said(8, { author_association: "COLLABORATOR" })]);
    const listed = [issue(4, { body: null, comments: comments.length, user: { login: "ada" }, author_association: "OWNER", created_at: "c4" }), issue(5)];
    const api = async (method, path) => (path.startsWith("/issues?") ? listed : comments);
    expect(await timerIssues(api, { timer: "3", runUrl: "u", secrets: [] }).open()).toEqual([
      {
        number: 4, title: "Disk is full", author: "ada", created: "c4", text: "",
        latestComments: [3, 4, 5, 6, 8].map((n) => ({ author: `user${n}`, created: `t${n}`, text: `c${n}` })),
      },
      { number: 5, title: "Disk is full", author: "github-actions[bot]", created: "2026-12-01T10:00:00Z", text: "91%", latestComments: [] },
    ]);
  });

  it("asks for the next page only after a full one, and adds the page to an address with no question mark", async () => {
    const asked = [];
    const full = Array.from({ length: 100 }, () => ({}));
    const pages = [full, full, []];
    const issueWithComments = issue(4, { comments: 1 });
    const api = async (method, path) => {
      asked.push(path);
      return path.startsWith("/issues?") ? [issueWithComments] : pages.shift();
    };
    await timerIssues(api, { timer: "3", runUrl: "u", secrets: [] }).open();
    expect(asked).toEqual([
      "/issues?state=open&labels=harness-timer-3&direction=asc&per_page=100&page=1",
      "/issues/4/comments?per_page=100&page=1",
      "/issues/4/comments?per_page=100&page=2",
      "/issues/4/comments?per_page=100&page=3",
    ]);
  });

  it("titles a finding with its first line, headings' hashes taken off, and signs the rest", async () => {
    const writes = [];
    const api = async (method, path, body) => (writes.push([method, path, body]), { number: 12 });
    const issues = timerIssues(api, { timer: "3", runUrl: "https://run", secrets: ["short", "the-long-secret"] });
    expect(await issues.finding({ text: "  ## Disk   \nline two\nline three\n" })).toBe("Opened issue #12.");
    expect(writes.slice(1)).toEqual([["POST", "/issues", { title: "Disk", body: "line two\nline three\n\n[Run of Harness timer 3](https://run)", labels: ["harness-timer-3"] }]]);
    writes.length = 0;
    await issues.finding({ text: "y".repeat(200) });
    expect(writes[1][2].title).toBe("y".repeat(200));
    expect(writes[1][2].body).toBe("\n\n[Run of Harness timer 3](https://run)");
  });

  it("makes a missing label with its colour and description", async () => {
    const writes = [];
    const api = async (method, path, body) => {
      if (method === "GET") throw Object.assign(new Error("Not found."), { status: 404 });
      writes.push([method, path, body]);
      return { number: 1 };
    };
    await timerIssues(api, { timer: "3", runUrl: "u", secrets: [] }).finding({ text: "Disk" });
    expect(writes[0]).toEqual(["POST", "/labels", { name: "harness-timer-3", color: "d4c5f9", description: "Found by Harness timer 3" }]);
  });

  it("comments only on an issue it read as open and labelled", async () => {
    const asked = [];
    const api = async (method, path, body) => (asked.push([method, path, body]), method === "GET" ? issue(4) : {});
    expect(await timerIssues(api, { timer: "3", runUrl: "u", secrets: [] }).comment({ issue: 4, text: " Done. \n" })).toBe("Commented on issue #4.");
    expect(asked).toEqual([["GET", "/issues/4", undefined], ["POST", "/issues/4/comments", { body: "Done.\n\n[Run of Harness timer 3](u)" }]]);
  });
});

// A child process as runTurn sees it: what it was sent, and lines it can say.
function fakeClaude() {
  const claude = new EventEmitter();
  claude.stdout = new PassThrough();
  claude.sent = [];
  claude.ended = false;
  claude.stdin = { write: (text) => claude.sent.push(text), end: () => (claude.ended = true) };
  claude.say = (line) => claude.stdout.write(`${line}\n`);
  return claude;
}
const tick = () => new Promise((resolve) => setImmediate(resolve));

describe("a timer's turn", () => {
  it("sends the message, denies each permission asked, ignores what is not JSON, and ends input at the result", async () => {
    const claude = fakeClaude();
    const turn = runTurn(claude, "Read the logs.");
    expect(claude.sent).toEqual([`${JSON.stringify({ type: "user", message: { role: "user", content: "Read the logs." } })}\n`]);
    claude.say("not json");
    claude.say('{"type":"assistant"}');
    claude.say('{"type":"control_request","request_id":"r1"}');
    await tick();
    expect(claude.ended).toBe(false);
    expect(JSON.parse(claude.sent[1])).toEqual({
      type: "control_response",
      response: { subtype: "success", request_id: "r1", response: { behavior: "deny", message: "Nobody can answer during a timer's run. Go on without it, or say in a finding what you could not check." } },
    });
    expect(claude.sent[1].endsWith("}\n")).toBe(true);
    claude.say('{"type":"result","is_error":false}');
    await tick();
    expect(claude.ended).toBe(true);
    expect(claude.sent).toHaveLength(2);
    claude.emit("close", 0);
    expect(await turn).toBe(null);
  });

  it("says why claude failed", async () => {
    const ended = async (lines, code) => {
      const claude = fakeClaude();
      const turn = runTurn(claude, "m");
      for (const line of lines) claude.say(line);
      await tick();
      claude.emit("close", code);
      return turn;
    };
    expect(await ended([], 0)).toBe("Claude ended with code 0 before it finished.");
    expect(await ended(['{"type":"result","is_error":true,"subtype":"error_max_turns"}'], 0)).toBe("Claude failed: error_max_turns.");
    expect(await ended(['{"type":"result","is_error":true,"subtype":"success","api_error_status":529}'], 0)).toBe("Claude failed: success, the API answered 529.");
    expect(await ended(['{"type":"result","is_error":false}'], 2)).toBe("Claude ended with code 2.");
  });

  it("says when claude could not be started", async () => {
    const claude = fakeClaude();
    const turn = runTurn(claude, "m");
    claude.emit("error", new Error("ENOENT"));
    expect(await turn).toBe("Claude could not be started.");
  });
});

describe("harness-command timer, run as a program", () => {
  const command = join(import.meta.dirname, "timer-command.js");

  it("asks timer.js through the run's requests folder and prints the answer", async () => {
    const folder = newFolder();
    const requests = join(folder, "timer-requests");
    mkdirSync(requests);
    writeFileSync(join(folder, "f"), "Disk is full");
    process.env.WORKER_REPORT_FILE = join(folder, "report.md");
    process.argv = [process.execPath, command, "comment", "#4", join(folder, "f")];
    const taken = [];
    const answering = setInterval(() => takeRequests(requests, (request) => (taken.push(request), "Commented on issue #4.")), 20);
    await import("./timer-command.js");
    clearInterval(answering);
    expect(taken).toEqual([{ verb: "comment", issue: 4, text: "Disk is full" }]);
    expect(printed).toEqual({ log: ["Commented on issue #4."], error: [] });
    expect(process.exitCode).toBe(undefined);
  });

  it("fails outside a timer's run, also with no report file named", async () => {
    delete process.env.WORKER_REPORT_FILE;
    process.chdir(newFolder());
    process.argv = [process.execPath, command, "finding", "f"];
    await import("./timer-command.js");
    expect(printed).toEqual({ log: [], error: ["Only a timer's run can write findings, and this is not one."] });
    expect(process.exitCode).toBe(1);
  });

  it("does nothing when imported, also by a program with no script", async () => {
    process.argv = [process.execPath];
    const { TIMER_REQUESTS } = await import("./timer-command.js");
    expect(TIMER_REQUESTS).toBe("timer-requests");
    expect(printed).toEqual({ log: [], error: [] });
  });
});

// timer.js imported with a `claude` that is a shell script, GitHub's API on this machine.
describe("a timer's run, in this process", () => {
  let server;
  afterEach(() => server?.close());

  async function runTimer(claude, env = {}) {
    const [checkout, bin, runFolder] = [newFolder(), newFolder(), join(newFolder(), "run")];
    mkdirSync(join(checkout, ".github/claude-timers"), { recursive: true });
    writeFileSync(join(checkout, ".github/claude-timers/3.md"), "Read the logs.");
    writeFileSync(join(bin, "claude"), `#!/bin/sh\nread -r message\n${claude}\n`);
    chmodSync(join(bin, "claude"), 0o755);
    const asked = [];
    server = createServer(async (request, response) => {
      let body = "";
      for await (const part of request) body += part;
      asked.push([request.method, request.url, body && JSON.parse(body)]);
      const path = request.url.replace("/repos/o/r", "");
      const answered = path.startsWith("/issues?") ? [] : path.startsWith("/labels/") ? {} : { number: 9 };
      response.writeHead(200).end(JSON.stringify(answered));
    });
    await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
    process.chdir(checkout);
    process.env = {
      PATH: `${bin}:${saved.env.PATH}`, HOME: newFolder(), TMPDIR: newFolder(), TIMER: "3", TIMER_RUN_FOLDER: runFolder, TIMER_KEPT_FOLDER: join(runFolder, "kept"),
      TIMER_SECRETS: '{"API_KEY":"the-secret-value"}', GH_TOKEN: "the-github-token", CLAUDE_CODE_OAUTH_TOKEN: "the-claude-token",
      GITHUB_REPOSITORY: "o/r", GITHUB_API_URL: `http://127.0.0.1:${server.address().port}`, GITHUB_SERVER_URL: "https://github.com", GITHUB_RUN_ID: "7", NODE_OPTIONS: saved.env.NODE_OPTIONS, ...env,
    };
    await import("./timer.js");
    const kept = (file) => readFileSync(join(runFolder, "kept", file), "utf8");
    return { asked, kept, runFolder };
  }
  const finished = `echo '{"type":"result","subtype":"success","is_error":false}'`;

  it("starts claude with the rules, the message and the run's files, writes what it asks, and leaves the next run its folder", async () => {
    const seen = join(newFolder(), "seen");
    const ask = `printf 'Disk is full\\n\\n91%%' > "$TMPDIR/f"; harness-command timer finding "$TMPDIR/f" > "$TMPDIR/answer"`;
    const { asked, kept, runFolder } = await runTimer(`{ printf '%s\\n' "$message"; echo "$WORKER_REPORT_FILE"; echo "$CLAUDE_ENV_FILE"; echo "$CLAUDE_CODE_DISABLE_AUTO_MEMORY"; cat "$CLAUDE_ENV_FILE"; echo "$PATH"; } > ${seen}\n${ask}\ncp "$TMPDIR/answer" ${seen}-answer\n${finished}`);
    expect(printed.log).toEqual(["::add-mask::the-secret-value", "Claude finished."]);
    expect(process.exitCode).toBe(undefined);
    const lines = readFileSync(seen, "utf8").split("\n");
    expect(JSON.parse(lines[0]).message.content).toMatch(/^Read the logs\.\n\n---\nThis is a run of Harness timer 3 on GitHub\. The folder kept between its runs is .*\/run\/kept\n\nThis timer has no open issues\.$/);
    expect(lines.slice(1, 5)).toEqual([join(runFolder, "report.md"), `${runFolder}-secrets.sh`, "1", "export API_KEY='the-secret-value'"]);
    expect(lines[5].startsWith(`${join(import.meta.dirname, "bin")}:`)).toBe(true);
    expect(readFileSync(`${seen}-answer`, "utf8")).toBe("Opened issue #9.\n");
    expect(asked[0].slice(0, 2)).toEqual(["GET", "/repos/o/r/issues?state=open&labels=harness-timer-3&direction=asc&per_page=100&page=1"]);
    expect(asked.at(-1)).toEqual(["POST", "/repos/o/r/issues", { title: "Disk is full", body: "91%\n\n[Run of Harness timer 3](https://github.com/o/r/actions/runs/7)", labels: ["harness-timer-3"] }]);
    const rules = readFileSync(join(runFolder, "rules.md"), "utf8");
    expect(rules.startsWith("<!--")).toBe(false);
    expect(rules).toBe(readFileSync(join(import.meta.dirname, "../prompts/timer-on-github.md"), "utf8").replace(/^<!--[\s\S]*?-->\n/, ""));
    const last = JSON.parse(kept("last-run.json"));
    expect(last).toEqual({ started: last.started, failed: false, url: "https://github.com/o/r/actions/runs/7" });
    expect(Date.parse(last.started)).toBeGreaterThan(Date.now() - 60_000);
    expect(kept("last-run.json").endsWith("}\n")).toBe(true);
  });

  it("refuses a finding that holds the GitHub or Claude token", async () => {
    const ask = (value) => `printf '%s' '${value}' > "$TMPDIR/f"; harness-command timer finding "$TMPDIR/f" 2>> "$TMPDIR/errors"`;
    const answers = join(newFolder(), "answers");
    const { asked } = await runTimer(`${ask("the-github-token")}\n${ask("the-claude-token")}\ncp "$TMPDIR/errors" ${answers}\n${finished}`);
    expect(readFileSync(answers, "utf8").match(/holds a secret's value/g)).toHaveLength(2);
    expect(asked.filter(([method]) => method !== "GET")).toEqual([]);
  });

  it("fails, saying why, when claude fails, and still leaves the next run its folder", async () => {
    const { kept } = await runTimer("exit 4");
    expect(printed.log).toEqual(["::add-mask::the-secret-value", "::error::Claude ended with code 4 before it finished."]);
    expect(process.exitCode).toBe(1);
    expect(JSON.parse(kept("last-run.json")).failed).toBe(true);
  });

  it.each([
    [{ TIMER: "3a" }, "The timer is not a number."],
    [{ TIMER: "a3" }, "The timer is not a number."],
    [{ CLAUDE_CODE_OAUTH_TOKEN: undefined }, "The repository has no secret CLAUDE_CODE_OAUTH_TOKEN, which Claude signs in with."],
  ])("does not start claude with %j", async (env, why) => {
    const started = join(newFolder(), "started");
    await runTimer(`touch ${started}`, env);
    expect(printed.log).toEqual([`::error::${why}`]);
    expect(process.exitCode).toBe(1);
    expect(existsSync(started)).toBe(false);
  });
});
