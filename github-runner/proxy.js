// Starts the prompt-trimming proxy of harness-command (harness-core/src/proxy.rs) on the runner, following the Trim
// prompts setting the Mac sends with the launch, as the Mac does for its own agents (harness-core/src/accounts/login.rs).
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";

// The port of the installed app's proxy on a Mac; the runner has no other.
const PROXY_PORT = 47817;
// The path the proxy answers with its build.
const STATUS_PATH = "/harness-proxy";
const WAIT = 5000;
const TRY_EVERY = 100;

// Resolves with `{ url }`, the base URL claude sends its requests to, or `{ why }` when claude is to go straight to the
// API: Trim prompts is off, the Mac sent no setting, or the proxy could not start. `binary` is harness-command;
// `captures` the folder the proxy keeps the copies of the first request in. Only tests pass the last argument.
export async function startProxy(launch, binary, captures, { start = spawn, wait = WAIT, port = PROXY_PORT } = {}) {
  if (launch.trimPrompts === false) return { why: "Trim prompts is off." };
  if (launch.trimPrompts !== true) return { why: "The Mac's Harness sends no Trim prompts setting." };
  if (!binary || !existsSync(binary)) return { why: "The runner has no harness-command to run the proxy with." };
  const proxy = start(binary, ["proxy", "--port", String(port), "--captures", captures], { stdio: "ignore" });
  let exited = false;
  proxy.on("exit", () => (exited = true));
  proxy.on("error", () => (exited = true));
  const url = `http://127.0.0.1:${port}`;
  for (const deadline = Date.now() + wait; !exited && Date.now() < deadline; await new Promise((r) => setTimeout(r, TRY_EVERY))) {
    if (await answers(url + STATUS_PATH)) return { url };
  }
  proxy.kill();
  return { why: exited ? "The proxy ended as it started." : "The proxy did not answer." };
}

const answers = (url) => fetch(url).then((r) => r.ok, () => false);
