// Starts the run's claude as Harness starts a worker's on the Mac (harness-core/src/agent/start.rs).
import { spawn } from "node:child_process";
import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { startProxy } from "./proxy.js";

const FLAGS = "-p --verbose --input-format stream-json --output-format stream-json --permission-prompt-tool stdio";
// What Claude's sandbox lets its commands reach: GitHub, and the package registries the checks install from.
const DOMAINS = ["github.com", "api.github.com", "*.githubusercontent.com", "registry.npmjs.org", "index.crates.io", "static.crates.io"];

// Where Claude Code keeps the session file of a conversation run in `folder`.
export const transcriptPath = (folder, session) => join(homedir(), ".claude/projects", folder.replace(/[^A-Za-z0-9]/g, "-"), `${session}.jsonl`);

const pluginFolder = (rulesFile) => join(dirname(rulesFile), "plugin");

// Writes Harness's own plugin, sent for a code-quality item: `files` holds each file's path and text.
function writePlugin(folder, files) {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), text);
  }
}

export function claudeArguments({ session, resume, model, persona, agents, plugin }, rulesFile) {
  const args = [...FLAGS.split(" "), resume ? "--resume" : "--session-id", session, "--agents", agents, "--append-system-prompt-file", rulesFile];
  // The report file is outside the checkout, where claude's sandbox would otherwise not let it write.
  args.push("--permission-mode", "auto", "--allowedTools", "Bash,Read,Edit,Write,Glob,Grep,Skill", "--add-dir", dirname(rulesFile));
  args.push("--settings", JSON.stringify({ sandbox: { network: { allowedDomains: DOMAINS } } }));
  // The deklonk skill writes its reports to /tmp.
  if (plugin) args.push("--plugin-dir", pluginFolder(rulesFile), "--add-dir", "/tmp");
  if (model) args.push("--model", model);
  if (persona) args.push("--agent", persona);
  return args;
}

// The variables every agent Harness starts gets (harness-core/src/tmux/rules.rs `AGENT_ENV`), over the runner's own,
// and with `proxy`, the prompt-trimming proxy's URL (proxy.js), its requests sent there.
export const claudeEnvironment = ({ environment }, env, proxy) => ({ ...env, ...environment, ...(proxy && { ANTHROPIC_BASE_URL: proxy }) });

// Starts claude through the prompt-trimming proxy when the Mac's Trim prompts setting is on, else, or when the proxy
// cannot start, straight to the API. HARNESS_PROXY_BINARY is the release's harness-command, which
// claude-worker-shared.yml fetches; claude gets the stand-in in bin/ instead. `proxyOptions` goes to startProxy.
export async function startClaudeThroughProxy(launch, paths, { HARNESS_PROXY_BINARY, ...env }, proxyOptions) {
  const { url, why } = await startProxy(launch, HARNESS_PROXY_BINARY, paths.captures, proxyOptions);
  const claude = startClaude(launch, paths, env, url);
  // In the errors the Mac keeps, not printed: the Actions log of a public repository can be read by anyone.
  if (why && launch.trimPrompts) appendFileSync(paths.errors, `Harness: claude runs without the prompt-trimming proxy. ${why}\n`);
  return claude;
}

function startClaude(launch, paths, env, proxy) {
  const folder = dirname(paths.report);
  const rulesFile = join(folder, "rules.md");
  mkdirSync(folder, { recursive: true });
  writeFileSync(rulesFile, launch.rules);
  if (launch.plugin) writePlugin(pluginFolder(rulesFile), launch.plugin);
  const claude = spawn("claude", claudeArguments(launch, rulesFile), { env: claudeEnvironment(launch, env, proxy), stdio: ["pipe", "pipe", "pipe"] });
  // Kept in files rather than printed: the Actions log of a public repository can be read by anyone.
  claude.stdout.on("data", (bytes) => appendFileSync(paths.outbox, bytes));
  claude.stderr.on("data", (bytes) => appendFileSync(paths.errors, bytes));
  claude.stdin.on("error", () => {});
  return claude;
}
