// Run on the GitHub runner: joins the test relay as a device, starts the claude the Mac asks for, and pipes its input
// and output. Prints nothing Claude says, as the Actions log is public. Ends when claude or the Mac does.
import { startClaude } from "./claude.mjs";
import { encryptedChannel } from "./frames.mjs";

const { RELAY_URL, ROOM, ENCRYPTION_KEY } = process.env;
const key = Buffer.from(ENCRYPTION_KEY, "base64url");
let claude;

function connect() {
  const socket = new WebSocket(`${RELAY_URL.replace(/^http/, "ws")}/r/${ROOM}/device`);
  socket.binaryType = "arraybuffer";
  let channel;
  const send = (message) => socket.send(channel.seal(message));
  socket.onmessage = ({ data }) => {
    if (typeof data === "string") return;
    const frame = Buffer.from(data);
    if (!channel) return void (channel = encryptedChannel(key, frame.toString(), "runner", "mac"));
    const { start, input } = channel.open(frame);
    if (start) claude = startClaude(start, send);
    if (input) claude.stdin.write(Buffer.from(input, "base64"));
  };
  // Before claude starts, the Mac proxy may not be there yet; after, losing it ends the run.
  socket.onclose = () => (claude ? process.exit(0) : setTimeout(connect, 3000));
}

connect();
