// Run in a tmux window on the Mac: claims the test relay's room, waits for the runner, then shows its terminal here
// and sends it what is typed. Usage: node mac.mjs <settings file>. Ctrl-] quits.
import { createPrivateKey, sign, randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { encryptedChannel } from "./frames.mjs";

const settings = JSON.parse(readFileSync(process.argv[2], "utf8"));
const roomKey = createPrivateKey(settings.roomPrivateKey);
const key = Buffer.from(settings.encryptionKey, "base64url");
const socket = new WebSocket(`${settings.relayUrl.replace(/^http/, "ws")}/r/${settings.room}/mac`);
socket.binaryType = "arraybuffer";
let runner; // { id, channel }

const send = (message) => runner && socket.send(Buffer.concat([runner.id, runner.channel.seal(message)]));
const sendSize = () => send({ size: [process.stdout.columns, process.stdout.rows] });
const quit = (reason) => {
  process.stdin.setRawMode?.(false);
  console.log(`\r\n${reason}`);
  process.exit(0);
};

function onRelayNotice({ challenge, claimed, open, closed }) {
  if (challenge) {
    const signature = sign(null, Buffer.from(`harness-relay-claim:${settings.room}:${challenge}`), roomKey);
    socket.send(JSON.stringify({ signature: signature.toString("base64url") }));
  }
  if (claimed) console.log("Waiting for the runner...");
  if (open) startRunnerChannel(Buffer.from(open, "hex"));
  if (closed && runner?.id.toString("hex") === closed) quit("The runner disconnected.");
}

function startRunnerChannel(id) {
  const session = randomBytes(16).toString("hex");
  runner = { id, channel: encryptedChannel(key, session, "mac", "runner") };
  // The session id is public: it only makes this connection's messages differ from every other's.
  socket.send(Buffer.concat([id, Buffer.from(session)]));
  sendSize();
}

function onRunnerFrame(frame) {
  if (!runner?.id.equals(frame.subarray(0, 8))) return;
  const { output } = runner.channel.open(frame.subarray(8));
  if (output) process.stdout.write(Buffer.from(output, "base64"));
}

socket.onmessage = ({ data }) => {
  if (typeof data !== "string") return onRunnerFrame(Buffer.from(data));
  // The relay's answer to the keep-alive ping is the one notice that is not JSON.
  if (data !== "pong") onRelayNotice(JSON.parse(data));
};
socket.onclose = ({ reason }) => quit(reason || "The relay closed the connection.");

process.stdin.setRawMode?.(true);
process.stdin.on("data", (typed) => (typed.includes(0x1d) ? quit("Quit.") : send({ input: typed.toString("base64") })));
process.stdout.on("resize", sendSize);
setInterval(() => socket.readyState === WebSocket.OPEN && socket.send("ping"), 30_000);
