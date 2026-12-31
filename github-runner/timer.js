// One run of a timer on a GitHub runner, without a Mac (.github/workflows/claude-timer-shared.yml): starts claude once
// with the timer's prompt and open issues, writes the issues it asks for, and fails when claude does. Prints nothing
// claude says.
import { randomUUID } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { startClaudeThroughProxy } from "./claude.js";
import { takeRequests } from "./requests.js";
import { TIMER_REQUESTS } from "./timer-command.js";
import { githubApi, timerIssues } from "./timer-issues.js";
import { promptPath, timerMessage } from "./timer-prompt.js";
import { maskCommands, readSecrets, secretsScript } from "./timer-secrets.js";
import { runTurn } from "./timer-turn.js";

const LOOK_EVERY = 300;
const LAST_RUN = "last-run.json";
// Without the comment at its top, as the app reads its own prompts (harness-core/src/prompts.rs).
const rules = () => readFileSync(join(import.meta.dirname, "../prompts/timer-on-github.md"), "utf8").replace(/^<!--[\s\S]*?-->\n/, "");

// The run's files, in `folder`, which claude's sandbox may write to; `keptFolder` is in it too.
function runPaths(folder) {
  return {
    captures: `${folder}-prompt-captures`,
    outbox: join(folder, "outbox.jsonl"),
    errors: join(folder, "stderr.log"),
    report: join(folder, "report.md"),
    requests: join(folder, TIMER_REQUESTS),
    // Beside the folder, so claude does not change what its commands start with.
    secrets: `${folder}-secrets.sh`,
  };
}

async function run({ TIMER: timer, TIMER_RUN_FOLDER: folder, TIMER_KEPT_FOLDER: keptFolder, TIMER_SECRETS, GH_TOKEN, ...env }) {
  if (!/^\d+$/.test(timer)) throw new Error("The timer is not a number.");
  if (!env.CLAUDE_CODE_OAUTH_TOKEN) throw new Error("The repository has no secret CLAUDE_CODE_OAUTH_TOKEN, which Claude signs in with.");
  const secrets = readSecrets(TIMER_SECRETS);
  for (const command of maskCommands(secrets)) console.log(command);

  const paths = runPaths(folder);
  for (const made of [paths.requests, keptFolder]) mkdirSync(made, { recursive: true });
  writeFileSync(paths.secrets, secretsScript(secrets), { mode: 0o600 });

  const api = githubApi({ repository: env.GITHUB_REPOSITORY, token: GH_TOKEN, apiUrl: env.GITHUB_API_URL });
  const runUrl = `${env.GITHUB_SERVER_URL}/${env.GITHUB_REPOSITORY}/actions/runs/${env.GITHUB_RUN_ID}`;
  const issues = timerIssues(api, {
    timer,
    runUrl,
    secrets: [...Object.values(secrets), GH_TOKEN, env.CLAUDE_CODE_OAUTH_TOKEN],
  });
  const message = timerMessage(readFileSync(promptPath(timer), "utf8"), { timer, keptFolder, issues: await issues.open() });

  const launch = { session: randomUUID(), agents: "{}", rules: rules(), environment: { CLAUDE_CODE_DISABLE_AUTO_MEMORY: "1" } };
  const PATH = `${join(import.meta.dirname, "bin")}:${env.PATH}`;
  const claude = await startClaudeThroughProxy(launch, paths, { ...env, PATH, WORKER_REPORT_FILE: paths.report, CLAUDE_ENV_FILE: paths.secrets });
  const writes = { finding: issues.finding, comment: issues.comment, close: issues.close };
  const look = setInterval(() => takeRequests(paths.requests, (request) => writes[request.verb](request)), LOOK_EVERY);
  const started = new Date().toISOString();
  const failed = await runTurn(claude, message);
  clearInterval(look);
  // For the next run, which also gets this folder when claude emptied it: GitHub saves no empty artifact.
  writeFileSync(join(keptFolder, LAST_RUN), `${JSON.stringify({ started, failed: failed !== null, url: runUrl })}\n`);
  if (failed) throw new Error(failed);
}

try {
  await run(process.env);
  console.log("Claude finished.");
} catch (error) {
  console.log(`::error::${error.message}`);
  process.exitCode = 1;
}
