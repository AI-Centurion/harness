// The connections the Mac opens to this runner's servers, each on a stream of the tunnel. The first message names the
// server's port, which must be one this runner lists. Then each side sends `data`, at most WINDOW bytes past what the
// other says it has `taken`, so a slow reader holds up its own connection only. A stream that ends closes its connection.
// The Mac's side is src-tauri/src/remote/runner/connections.rs.
import { connect as connectTcp } from "node:net";
import { connect as connectTls } from "node:tls";
import { FILES } from "./tunnel.js";

export const WINDOW = 512 * 1024;
const TAKEN_EVERY = WINDOW / 4;
const PART = 32 * 1024;
const NOTHING = Buffer.alloc(0);

// `addressOf(port)` is the address of the listed server at `port`; `tunnel()` is the open tunnel.
export function connections(addressOf, tunnel) {
  const open = new Map();
  return {
    receive: (event) => receive(open, addressOf, tunnel, event),
    // The tunnel is gone, and every stream on it.
    closeAll: () => closeAll(open),
  };
}

function receive(open, addressOf, tunnel, { stream, message, end }) {
  const connection = open.get(stream);
  if (connection && message) applyMessage(open, stream, connection, message);
  else if (!connection && asksToConnect(stream, message)) connect(open, addressOf, tunnel, stream, message.header.port);
  if (!end) return;
  open.delete(stream);
  connection?.socket.destroySoon();
}

const asksToConnect = (stream, message) => message?.header.op === "connect" && stream > FILES;

function connect(open, addressOf, tunnel, stream, port) {
  const send = (header, body, end) => tunnel()?.send(header, body, { stream, end });
  const address = addressOf(port);
  if (!address) return send({ op: "refused", why: "This runner lists no server at that port." }, undefined, true);
  const socket = openSocket(address, port);
  socket.setNoDelay(true);
  const connection = { socket, mayGet: WINDOW, maySend: WINDOW, waiting: NOTHING, closed: false, taken: 0, send };
  open.set(stream, connection);
  socket.on("data", (bytes) => {
    connection.waiting = Buffer.concat([connection.waiting, bytes]);
    sendWaiting(open, stream, connection);
  });
  socket.on("error", () => {});
  socket.on("close", () => {
    connection.closed = true;
    sendWaiting(open, stream, connection);
  });
}

function openSocket(address, port) {
  const to = { host: "localhost", port };
  // The server is on this machine, so a development certificate is fine.
  return address.startsWith("https:") ? connectTls({ ...to, rejectUnauthorized: false }) : connectTcp(to);
}

// Sends what the server wrote as far as the Mac allows, and reads on once none waits. The stream ends after the last.
function sendWaiting(open, stream, connection) {
  while (connection.waiting.length && connection.maySend) {
    const part = connection.waiting.subarray(0, Math.min(PART, connection.maySend));
    connection.waiting = connection.waiting.subarray(part.length);
    connection.maySend -= part.length;
    connection.send({ op: "data" }, part);
  }
  if (connection.waiting.length) return connection.socket.pause();
  connection.socket.resume();
  if (connection.closed && open.get(stream) === connection) {
    open.delete(stream);
    connection.send(null, undefined, true);
  }
}

function applyMessage(open, stream, connection, { header, body }) {
  if (header.op === "taken") {
    connection.maySend += header.bytes;
    return sendWaiting(open, stream, connection);
  }
  if (header.op !== "data") return;
  connection.mayGet -= body.length;
  if (connection.mayGet < 0) throw new Error("The Mac sent more than it may.");
  connection.socket.write(body, () => reportTaken(connection, body.length));
}

// Tells the Mac what the server has taken, once that is enough to be worth a message.
function reportTaken(connection, bytes) {
  connection.taken += bytes;
  if (connection.taken < TAKEN_EVERY) return;
  connection.mayGet += connection.taken;
  connection.send({ op: "taken", bytes: connection.taken });
  connection.taken = 0;
}

function closeAll(open) {
  const sockets = [...open.values()].map((c) => c.socket);
  open.clear();
  sockets.forEach((s) => s.destroy());
}
