// The servers Claude starts on this runner with `harness-command server` (server-command.js), as on the Mac
// (harness-core/src/servers.rs). Claude's commands run in a sandbox without a network the runner shares, so the command
// leaves a request in a file and this process, outside the sandbox, starts the server and answers in another.
// A server runs in the checkout itself, so its live reload sees each edit.
import { closeSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { spawn } from "node:child_process";
import { join } from "node:path";
import { answers } from "./server-answers.js";
import { sandboxed } from "./server-sandbox.js";

export const REQUESTS = "server-requests";
const WAIT_LIMIT = 90_000;
const TRY_EVERY = 250;
const LOG_LINES = 40;
const NAME = /^(?!\.)[A-Za-z0-9._-]{1,64}$/;
const LOCAL = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]"];

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// The server's address on this runner and the path its page opens at, or why `url` is no address of one.
export function readAddress(url) {
  const parsed = URL.canParse(url) ? new URL(url) : null;
  if (!parsed || !/^https?:$/.test(parsed.protocol)) throw new Error(`${url} is not an http or https address.`);
  if (!LOCAL.includes(parsed.hostname)) throw new Error(`${url} is not on this runner: use http://localhost:<port>.`);
  const port = Number(parsed.port || (parsed.protocol === "https:" ? 443 : 80));
  return { address: `${parsed.protocol}//localhost:${port}`, port, path: parsed.pathname + parsed.search + parsed.hash };
}

// `folder` is the run's own, which Claude's sandbox may write to; `start` runs a command, writing to a log file.
export function runnerServers(folder, start = startSandboxed) {
  const requests = join(folder, REQUESTS);
  mkdirSync(requests, { recursive: true });
  const servers = new Map();
  const act = (request) => actOnRequest(servers, folder, start, request);
  return {
    // Answers each request that has arrived since.
    takeRequests: () => takeRequests(requests, act),
    // What the Mac lists: the servers for the user.
    listed: () => listUserFacing(servers),
    // The address of the listed server at `port`, while it runs.
    addressOf: (port) => findRunningAt(servers, port)?.address,
    stopAt: (port) => stopUserFacingAt(servers, port),
  };
}

async function actOnRequest(servers, folder, start, request) {
  if (request.stop === undefined) return openServer(servers, folder, start, request);
  if (await stopServer(servers, request.stop)) return `Stopped ${request.stop}.`;
  throw new Error(`No server is called ${request.stop}. ${nameServers(servers)}`);
}

function nameServers(servers) {
  const names = [...servers.keys()].join(", ");
  return names ? `This runner's servers: ${names}.` : "This runner has no servers.";
}

async function openServer(servers, folder, start, { name, url, command, userFacing, wait }) {
  refuseUnusable(name, command);
  const at = readAddress(url);
  refuseTakenPort(servers, name, at.port);
  await stopServer(servers, name);
  const log = join(folder, `server-${name}.log`);
  const server = { name, userFacing: !!userFacing, log, running: true, ...at, process: start(command, log) };
  server.ended = new Promise((resolve) => server.process.once("close", resolve).once("error", resolve)).then(() => (server.running = false));
  servers.set(name, server);
  if (wait) await untilItAnswers(server);
  return describeStarted(name, url, log, userFacing, wait);
}

function refuseUnusable(name, command) {
  if (!NAME.test(name)) throw new Error(`"${name}" is no server name: use up to 64 letters, digits, dots, dashes and underscores, not starting with a dot.`);
  if (!command?.trim()) throw new Error("The command is empty.");
}

function refuseTakenPort(servers, name, port) {
  const taken = [...servers.values()].find((s) => s.name !== name && s.running && s.port === port);
  if (taken) throw new Error(`${taken.name} already uses port ${port}. Give ${name} another.`);
}

function describeStarted(name, url, log, userFacing, wait) {
  const seen = userFacing ? "The user opens it from the project's row, on the Mac or the phone, until you stop it or this runner ends." : "It is yours alone: the user does not see it, and it ends with this runner.";
  return `${name} runs at ${url} on this runner, from this folder, so it sees your edits. ${seen} To stop it, run \`harness-command server stop ${name}\`. Its output goes to ${log}.${wait ? " It answers now." : ""}`;
}

async function stopServer(servers, name) {
  const server = servers.get(name);
  if (!server) return false;
  servers.delete(name);
  server.process.kill("SIGTERM");
  const killed = setTimeout(() => server.process.kill("SIGKILL"), 3000);
  await server.ended;
  clearTimeout(killed);
  return true;
}

function takeRequests(requests, act) {
  for (const file of readdirSync(requests).filter((f) => f.endsWith(".request"))) {
    const path = join(requests, file);
    const text = readFileSync(path, "utf8");
    rmSync(path);
    const answer = (body) => writeAnswer(path, body);
    Promise.resolve()
      .then(() => act(JSON.parse(text)))
      .then((said) => answer({ said }), (error) => answer({ failed: error.message }));
  }
}

function writeAnswer(requestPath, body) {
  const answered = requestPath.replace(/request$/, "answer");
  writeFileSync(`${answered}.part`, JSON.stringify(body));
  renameSync(`${answered}.part`, answered);
}

const listUserFacing = (servers) => [...servers.values()].filter((s) => s.userFacing).map(({ name, address, path, running }) => ({ name, address, path, running }));

const findRunningAt = (servers, port) => [...servers.values()].find((s) => s.userFacing && s.running && s.port === port);

const stopUserFacingAt = (servers, port) => Promise.all([...servers.values()].filter((s) => s.userFacing && s.port === port).map((s) => stopServer(servers, s.name)));

async function untilItAnswers(server) {
  const until = Date.now() + WAIT_LIMIT;
  while (Date.now() < until) {
    const answered = await answers(server.address + server.path);
    if (!server.running) throw new Error(`${server.name} exited before it answered. Fix what its log shows, then run the command again.\n${endOf(server.log)}`);
    if (answered) return;
    await pause(TRY_EVERY);
  }
  throw new Error(`${server.name} did not answer at ${server.address} within ${WAIT_LIMIT / 1000} seconds. It is still running: if its log shows it is still starting, give it more time; if it listens at another address, start it again with that one.\n${endOf(server.log)}`);
}

const endOf = (log) => `--- end of ${log} ---\n${existsSync(log) ? readFileSync(log, "utf8").trimEnd().split("\n").slice(-LOG_LINES).join("\n") : ""}`;

function startSandboxed(command, log) {
  const output = openSync(log, "w");
  try {
    const [program, ...args] = sandboxed(command);
    return spawn(program, args, { stdio: ["ignore", output, output], env: withoutSecrets(process.env) });
  } finally {
    closeSync(output);
  }
}

// The runner's variables without the ones that let a program act as Claude, the run or GitHub Actions.
export const withoutSecrets = (env) => Object.fromEntries(Object.entries(env).filter(([name]) => !/TOKEN|SECRET|KEY|PASSWORD|^ACTIONS_|^ROOM$|^RELAY_ORIGIN$/.test(name)));
