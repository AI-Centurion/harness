// Runs one task's claude on a GitHub runner for the Harness on a Mac: connects to it through the relay, gets what to
// start, and carries claude's messages both ways until the Mac says to stop. Prints nothing claude says.
import { appendFileSync, readFileSync, unlinkSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { startClaude, transcriptPath } from "./claude.js";
import { runFiles, readFrom, sizeOf } from "./files.js";
import { checkOut, saveToken, setUpGit } from "./github.js";
import { wholeLines } from "./images.js";
import { keyPair } from "./key.js";
import { startProxy } from "./proxy.js";
import { openTunnel, Refused } from "./tunnel.js";

const LOOK_EVERY = 300;
const RETRY_AFTER = 5000;

const { RELAY_ORIGIN, ROOM, MAC_KEY, RUN_ID, RUN_KEY_FILE } = process.env;
const device = await keyPair(readFileSync(RUN_KEY_FILE));
// Gone before claude starts, so it cannot read it.
unlinkSync(RUN_KEY_FILE);

const folder = join(process.env.RUNNER_TEMP ?? tmpdir(), `harness-run-${RUN_ID}`);
const url = `${RELAY_ORIGIN.replace(/^http/, "ws")}/r/${ROOM}/runner`;

let launch;
let files;
let claude;
// Set as claude's start begins: the proxy may take a moment to answer.
let starting = false;
let hasToken = false;
// How much of the inbox claude has been given, counting a line it has not had all of yet.
let fed = 0;
let giveLines;

function receive({ header, body }) {
  if (header.op === "stop") {
    claude?.kill();
    process.exit(0);
  }
  if (header.op === "launch") {
    launch ??= JSON.parse(new TextDecoder().decode(body));
    files ??= runFiles(folder, transcriptPath(process.cwd(), launch.session), launch.attachments);
  }
  if (header.op === "token") {
    saveToken(homedir(), new TextDecoder().decode(body));
    hasToken = true;
  }
  if (header.op === "append") files.append(header, body);
  if (header.op === "image failed") files.imageFailed(header);
}

// Starts claude once all it needs has arrived, the session file to resume in full: through the prompt-trimming proxy
// when the Mac's Trim prompts setting is on, else, or when the proxy cannot start, straight to the API.
async function startWhenReady() {
  if (starting || !launch || !hasToken || sizeOf(files.paths.transcript) < (launch.transcriptStart ?? 0)) return;
  starting = true;
  checkOut(launch.branch);
  setUpGit(homedir(), launch.author);
  // HARNESS_PROXY_BINARY is the release's harness-command, which claude-worker-shared.yml fetches; claude gets the
  // stand-in in bin/ instead.
  const { HARNESS_PROXY_BINARY, ...env } = process.env;
  const { url, why } = await startProxy(launch, HARNESS_PROXY_BINARY, files.paths.captures);
  // In the errors the Mac keeps, not printed: the Actions log of a public repository can be read by anyone.
  if (why && launch.trimPrompts) appendFileSync(files.paths.errors, `Harness: claude runs without the prompt-trimming proxy. ${why}\n`);
  const PATH = `${join(import.meta.dirname, "bin")}:${env.PATH}`;
  claude = startClaude(launch, files.paths, { ...env, PATH, WORKER_REPORT_FILE: files.paths.report }, url);
  giveLines = wholeLines(files.withRunnerPaths, (bytes) => claude.stdin.write(bytes));
}

// Sends the proxy's copies of the first request once they are there, when the Mac says it has none.
function sendPromptCopies(held, send) {
  if (held.prompt !== false) return;
  const copies = files.promptCopies(launch.session);
  if (!copies) return;
  send(copies.header, copies.body);
  held.prompt = true;
}

// Gives claude the inbox a whole line at a time, with the runner's path to each image the Mac sent.
function feed() {
  for (let bytes; claude && (bytes = readFrom(files.paths.inbox, fed)).length; fed += bytes.length) giveLines(bytes);
}

// One connection, until it closes. Ends the process once claude has ended and the Mac holds everything it wrote.
async function connect() {
  let ended;
  const closed = new Promise((resolve) => (ended = resolve));
  const hello = { run: RUN_ID, has: files?.has() ?? { inbox: 0, transcript: 0, images: {} } };
  const macKey = Buffer.from(MAC_KEY, "base64url");
  const tunnel = await openTunnel({ url, macKey, device, hello, receive, closed: ended });
  const held = { ...tunnel.held };
  // Every file was at the Mac as this connection began, so nothing sent on an earlier one was lost.
  const exited = claude && claude.exitCode !== null;
  if (exited && files.heldAll(held)) process.exit(claude.exitCode);
  let sentReport;
  const look = setInterval(() => {
    startWhenReady();
    feed();
    if (!claude) return;
    const allSent = files.sendNew(held, tunnel.send);
    sendPromptCopies(held, tunnel.send);
    const report = files.report();
    if (report && !report.equals(sentReport ?? Buffer.alloc(0))) tunnel.send({ op: "append", file: "report" }, (sentReport = report));
    // Connecting again shows what arrived.
    if (claude.exitCode !== null && allSent) tunnel.close();
  }, LOOK_EVERY);
  await closed;
  clearInterval(look);
}

for (;;) {
  await connect().catch((error) => {
    console.log(error.message);
    if (!(error instanceof Refused)) return;
    claude?.kill();
    process.exit(0);
  });
  await new Promise((resolve) => setTimeout(resolve, RETRY_AFTER));
}
