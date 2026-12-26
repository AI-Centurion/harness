// Trial only: starts a task's claude as main.js does, with the prompt from this file in place of the Mac's connection.
import { randomUUID } from "node:crypto";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { startClaudeThroughProxy, transcriptPath } from "./claude.js";
import { runFiles } from "./files.js";
import { checkOut, saveToken, setUpGit } from "./github.js";

const { GH_TOKEN, TASK, BRANCH, ...env } = process.env;
const folder = join(env.RUNNER_TEMP, "harness-run-trial");
mkdirSync(folder, { recursive: true });
const session = randomUUID();
const files = runFiles(folder, transcriptPath(process.cwd(), session));
const read = (path) => readFileSync(join(process.cwd(), path), "utf8");
const TASKS = {
  e2e: `Item 1. The brief: every screenshot in e2e/*-snapshots was deleted from this branch. Take them again.
- [ ] Run exactly: harness-command run-on-github "npm run e2e:update"   Do what it answers.
- [ ] When the screenshots are pushed, run npm run e2e and check that it passes. A run can take more than ten minutes: use run_in_background and end your turn.
Open no pull request. In the report, quote the full answer of harness-command and its exit code, the last lines of both runs, the pushed commit, and anything that failed because of the sandbox. Change no other file.`,
  deklonk: `Item 2. The brief: pull request #${env.PULL_REQUEST} of this branch adds src/util/trialSize.ts. Work on this branch, in that pull request; make no new branch and no new pull request.
- [ ] Run exactly: harness-command run-on-github "/harness:deklonk changed functions"   Do what it answers, for the function in src/util/trialSize.ts only.
In the report, quote the full answer of harness-command and its exit code, the before and after table, how each of crapper, mutator, the harness:deklonk skill and the clean-code skill was found, and anything that failed because of the sandbox.`,
};
saveToken(homedir(), GH_TOKEN);
checkOut(BRANCH);
setUpGit(homedir(), { name: "github-actions[bot]", email: "41898282+github-actions[bot]@users.noreply.github.com" });
const launch = {
  session, model: "opus", agents: "{}", rules: `${read("prompts/production.md")}\n${read("prompts/worker-on-github.md")}`,
  plugin: Object.fromEntries([".claude-plugin/plugin.json", "deklonk/SKILL.md"].map((path) => [path, read(join("skills", path))])),
  environment: { CLAUDE_CODE_DISABLE_AUTO_MEMORY: "1" },
};
const PATH = `${join(import.meta.dirname, "bin")}:${env.PATH}`;
const claude = await startClaudeThroughProxy(launch, files.paths, { ...env, PATH, WORKER_REPORT_FILE: files.paths.report });
claude.stdin.write(`${JSON.stringify({ type: "user", message: { role: "user", content: TASKS[TASK] } })}\n`);
claude.on("exit", (code) => process.exit(existsSync(files.paths.report) ? 0 : code || 1));
setInterval(() => {
  if (existsSync(files.paths.report)) setTimeout(() => claude.kill(), 30_000);
}, 5000);
