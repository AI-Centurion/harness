// Waits for Harness to start item <n>'s worker, then puts the proxy in its place: a new process group reading the same
// inbox and writing the same outbox, named in the agent's pid file, so Harness takes it for the worker.
// Usage: node take-over.mjs <settings file> <item number>
import { execFileSync, spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const [settingsFile, item] = process.argv.slice(2);
const data = join(homedir(), "Library/Application Support/dev.harness.desktop");
const workerHandle = () =>
  execFileSync("sqlite3", ["-readonly", join(data, "harness.db"), `select worker_pane from queue_items where id=${Number(item)} and state='working'`], { encoding: "utf8" }).trim();

let handle;
while (!(handle = workerHandle())) await new Promise((wake) => setTimeout(wake, 200));
const agent = join(data, "agents", handle.replace(/^json:/, ""));
const quoted = (path) => `'${path.replaceAll("'", "'\\''")}'`;
const proxy = [join(import.meta.dirname, "mac.mjs"), settingsFile, join(data, `launch-${item}.sh`), join(data, "queue-reports", `${item}.md`)];
const script = `tail -n +1 -f ${quoted(join(agent, "inbox.jsonl"))} | ${[process.execPath, ...proxy].map(quoted).join(" ")} >> ${quoted(join(agent, "outbox.jsonl"))} 2>> ${quoted(join(agent, "stderr.log"))}; kill -TERM 0`;

const localWorker = Number(readFileSync(join(agent, "pid"), "utf8"));
const replacement = spawn("/bin/sh", ["-c", script], { detached: true, stdio: "ignore" });
replacement.unref();
// The pid file changes before the local worker ends, so Harness never finds the worker gone.
writeFileSync(join(agent, "pid"), String(replacement.pid));
process.kill(-localWorker, "SIGTERM");
console.log(`Item ${item}'s worker ${handle} is now the runner's claude.`);
