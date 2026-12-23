// Starts the runner's claude as Harness starts a worker's, sends back what it prints, and its report once written.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { inBase64Chunks } from "./frames.mjs";
import { sendTranscriptAsItGrows } from "./transcript.mjs";

const flags = "-p --verbose --input-format stream-json --output-format stream-json --permission-prompt-tool stdio";

export function startClaude(launch, send) {
  const folder = join(tmpdir(), `worker-${launch.sessionId}`);
  const rulesFile = join(folder, "rules.md");
  const reportFile = join(folder, "report.md");
  mkdirSync(folder, { recursive: true });
  writeFileSync(rulesFile, launch.rules);
  const env = claudeEnvironment(reportFile);
  const claude = spawn("claude", claudeArguments(launch, rulesFile), { env, stdio: ["pipe", "pipe", "pipe"] });
  claude.stderr.on("data", (bytes) => send({ error: bytes.toString().slice(0, 20_000) }));
  claude.stdout.on("data", (bytes) => inBase64Chunks(bytes, (output) => send({ output })));
  claude.on("exit", () => setTimeout(() => process.exit(0), 2000));
  sendReportWhenWritten(reportFile, send);
  sendTranscriptAsItGrows(launch.sessionId, send);
  return claude;
}

function claudeArguments({ sessionId, model, persona, agents }, rulesFile) {
  const args = [...flags.split(" "), "--session-id", sessionId, "--agents", agents, "--append-system-prompt-file", rulesFile];
  args.push("--permission-mode", "auto", "--allowedTools", "Bash,Read,Edit,Write,Glob,Grep,Skill");
  // The report file is outside the checkout, where claude's sandbox would otherwise not let it write.
  args.push("--add-dir", dirname(rulesFile));
  if (model) args.push("--model", model);
  if (persona) args.push("--agent", persona);
  return args;
}

// The relay's secrets stay out of claude's environment; `bin` holds the stand-in harness-command.
function claudeEnvironment(reportFile) {
  const { ENCRYPTION_KEY, ROOM, RELAY_URL, ...env } = process.env;
  const PATH = `${join(import.meta.dirname, "bin")}:${env.PATH}`;
  return { ...env, PATH, WORKER_REPORT_FILE: reportFile };
}

function sendReportWhenWritten(reportFile, send) {
  let sentReport;
  setInterval(() => {
    const report = existsSync(reportFile) && readFileSync(reportFile, "utf8");
    if (report && report !== sentReport) send({ report: (sentReport = report) });
  }, 1000);
}
