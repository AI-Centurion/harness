// Runs one task's claude on a GitHub runner for the Harness on a Mac: connects to it through the relay, gets what to
// start, and carries claude's messages both ways until the Mac says to stop. Prints nothing claude says.
import { readFileSync, unlinkSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { startClaudeThroughProxy, transcriptPath } from "./claude.js";
import { runFiles, readFrom, sizeOf } from "./files.js";
import { automergeRequests, STOPPED } from "./automerge.js";
import { ANSWERED, itemRequests } from "./item.js";
import { checkOut, saveToken, setUpGit } from "./github.js";
import { wholeLines } from "./images.js";
import { connections } from "./connections.js";
import { keyPair } from "./key.js";
import { directLink } from "./rtc.js";
import { runnerServers } from "./servers.js";
import { CONTROL, FILES, openTunnel, Refused, relayAddress } from "./tunnel.js";

const LOOK_EVERY = 300;
const RETRY_AFTER = 5000;

const { MAC_KEY, RUN_ID, RUN_KEY_FILE } = process.env;
const device = await keyPair(readFileSync(RUN_KEY_FILE));
// Gone before claude starts, so it cannot read it.
unlinkSync(RUN_KEY_FILE);

const folder = join(process.env.RUNNER_TEMP ?? tmpdir(), `harness-run-${RUN_ID}`);
const url = relayAddress(process.env);

let launch;
let files;
let claude;
// Set as claude's start begins: the proxy may take a moment to answer.
let starting = false;
let hasToken = false;
// How much of the inbox claude has been given, counting a line it has not had all of yet.
let fed = 0;
let giveLines;
let tunnel;
let direct;
const servers = runnerServers(folder);
const automerge = automergeRequests(folder);
const item = itemRequests(folder);
const serverConnections = connections(servers.addressOf, () => tunnel);

function receive(arrived) {
  if (arrived.stream === CONTROL) return fromMac(arrived.message);
  if (arrived.stream !== FILES) return serverConnections.receive(arrived);
  if (arrived.message) receiveFile(arrived.message);
}

function fromMac({ header }) {
  if (header.op === "stop server") servers.stopAt(header.port);
  if (header.op === "rtc answer") direct?.answered(header.sdp);
  if (header.op === STOPPED) automerge.answered(header);
  if (header.op === ANSWERED) item.answered(header);
}

function receiveFile({ header, body }) {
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

// Starts claude once all it needs has arrived, the session file to resume in full.
async function startWhenReady() {
  if (starting || !launch || !hasToken || sizeOf(files.paths.transcript) < (launch.transcriptStart ?? 0)) return;
  starting = true;
  checkOut(launch.branch);
  setUpGit(homedir(), launch.author);
  const PATH = `${join(import.meta.dirname, "bin")}:${process.env.PATH}`;
  claude = await startClaudeThroughProxy(launch, files.paths, { ...process.env, PATH, WORKER_REPORT_FILE: files.paths.report });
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
  tunnel = await openTunnel({ url, macKey, device, hello, receive, closed: ended });
  const held = { ...tunnel.answer.held };
  // Every file was at the Mac as this connection began, so nothing sent on an earlier one was lost.
  const exited = claude && claude.exitCode !== null;
  if (exited && files.heldAll(held)) process.exit(claude.exitCode);
  // An older Harness closes the connection for a message it does not know.
  const knowsServers = tunnel.answer.servers;
  direct = knowsServers && directLink(tunnel);
  const toMac = (header) => tunnel.send(header, undefined, { stream: CONTROL });
  let sentReport;
  let sentServers;
  const look = setInterval(() => {
    startWhenReady();
    feed();
    servers.takeRequests();
    automerge.takeRequests(toMac, tunnel.answer.automerge === true);
    item.takeRequests(toMac, tunnel.answer.briefBoxes === true);
    const listed = JSON.stringify(servers.listed());
    if (knowsServers && listed !== sentServers) tunnel.send({ op: "servers", servers: JSON.parse((sentServers = listed)) }, undefined, { stream: CONTROL });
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
  direct?.end();
  serverConnections.closeAll();
  automerge.dropped();
  item.dropped();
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
