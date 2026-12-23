// Run on the GitHub runner: joins the test relay as a device and connects it to the tmux session holding Claude.
// Prints nothing from the terminal, as the Actions log is public. Ends when that tmux session does.
import { spawn, spawnSync } from "node:child_process";
import { encryptedChannel } from "./frames.mjs";

const { RELAY_URL, ROOM, ENCRYPTION_KEY, TMUX_SESSION = "claude" } = process.env;
const key = Buffer.from(ENCRYPTION_KEY, "base64url");
const alive = () => spawnSync("tmux", ["has-session", "-t", TMUX_SESSION]).status === 0;
let terminal;

function attach([columns, rows], onOutput) {
  terminal?.kill();
  // `script` gives tmux the pseudo-terminal it needs; a new size is a new attach, which redraws the screen.
  const command = `stty cols ${Number(columns) || 80} rows ${Number(rows) || 24}; exec tmux attach -t ${TMUX_SESSION}`;
  terminal = spawn("script", ["-qfc", command, "/dev/null"], { env: { ...process.env, TERM: "xterm-256color" } });
  terminal.stdout.on("data", onOutput);
}

function connect() {
  const socket = new WebSocket(`${RELAY_URL.replace(/^http/, "ws")}/r/${ROOM}/device`);
  socket.binaryType = "arraybuffer";
  let channel;
  socket.onmessage = ({ data }) => {
    if (typeof data === "string") return;
    const frame = Buffer.from(data);
    if (!channel) return void (channel = encryptedChannel(key, frame.toString(), "runner", "mac"));
    const message = channel.open(frame);
    if (message.size) attach(message.size, (output) => socket.send(channel.seal({ output: output.toString("base64") })));
    if (message.input) terminal?.stdin.write(Buffer.from(message.input, "base64"));
  };
  // The Mac proxy may not be there yet, or may have been restarted.
  socket.onclose = () => {
    terminal?.kill();
    setTimeout(connect, 3000);
  };
}

connect();
setInterval(() => alive() || process.exit(0), 5000);
