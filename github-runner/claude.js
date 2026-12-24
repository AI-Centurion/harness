// Starts the run's claude as Harness starts a worker's on the Mac (harness-core/src/agent/start.rs).
import { spawn } from "node:child_process";
import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";

const FLAGS = "-p --verbose --input-format stream-json --output-format stream-json --permission-prompt-tool stdio";
// What Claude's sandbox lets its commands reach: GitHub, and the package registries the checks install from.
const DOMAINS = ["github.com", "api.github.com", "*.githubusercontent.com", "registry.npmjs.org", "index.crates.io", "static.crates.io"];

// Where Claude Code keeps the session file of a conversation run in `folder`.
export const transcriptPath = (folder, session) => join(homedir(), ".claude/projects", folder.replace(/[^A-Za-z0-9]/g, "-"), `${session}.jsonl`);

export function claudeArguments({ session, resume, model, persona, agents }, rulesFile) {
  const args = [...FLAGS.split(" "), resume ? "--resume" : "--session-id", session, "--agents", agents, "--append-system-prompt-file", rulesFile];
  // The report file is outside the checkout, where claude's sandbox would otherwise not let it write.
  args.push("--permission-mode", "auto", "--allowedTools", "Bash,Read,Edit,Write,Glob,Grep,Skill", "--add-dir", dirname(rulesFile));
  args.push("--settings", JSON.stringify({ sandbox: { network: { allowedDomains: DOMAINS } } }));
  if (model) args.push("--model", model);
  if (persona) args.push("--agent", persona);
  return args;
}

// The variables every agent Harness starts gets (harness-core/src/tmux/rules.rs `AGENT_ENV`), over the runner's own.
export const claudeEnvironment = ({ environment }, env) => ({ ...env, ...environment });

export function startClaude(launch, paths, env) {
  const folder = dirname(paths.report);
  const rulesFile = join(folder, "rules.md");
  mkdirSync(folder, { recursive: true });
  writeFileSync(rulesFile, launch.rules);
  const claude = spawn("claude", claudeArguments(launch, rulesFile), { env: claudeEnvironment(launch, env), stdio: ["pipe", "pipe", "pipe"] });
  // Kept in files rather than printed: the Actions log of a public repository can be read by anyone.
  claude.stdout.on("data", (bytes) => appendFileSync(paths.outbox, bytes));
  claude.stderr.on("data", (bytes) => appendFileSync(paths.errors, bytes));
  claude.stdin.on("error", () => {});
  return claude;
}
