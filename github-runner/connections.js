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

// `addressOf(port)` is the address of the listed server at `port`; `tunnel()` is the open tunnel.
export function connections(addressOf, tunnel) {
  const open = new Map();

  function connect(stream, port) {
    const send = (header, body, end) => tunnel()?.send(header, body, { stream, end });
    const address = addressOf(port);
    if (!address) return send({ op: "refused", why: "This runner lists no server at that port." }, undefined, true);
    const to = { host: "localhost", port };
    // The server is on this machine, so a development certificate is fine.
    const socket = address.startsWith("https:") ? connectTls({ ...to, rejectUnauthorized: false }) : connectTcp(to);
    socket.setNoDelay(true);
    const connection = { socket, mayGet: WINDOW, mayRead: WINDOW, taken: 0, send };
    open.set(stream, connection);
    socket.on("data", (bytes) => {
      for (let at = 0; at < bytes.length; at += PART) send({ op: "data" }, bytes.subarray(at, at + PART));
      connection.mayRead -= bytes.length;
      if (connection.mayRead <= 0) socket.pause();
    });
    socket.on("error", () => {});
    socket.on("close", () => open.delete(stream) && send(null, undefined, true));
  }

  function arrived(connection, { header, body }) {
    if (header.op === "taken") {
      connection.mayRead += header.bytes;
      if (connection.mayRead > 0) connection.socket.resume();
      return;
    }
    if (header.op !== "data") return;
    connection.mayGet -= body.length;
    if (connection.mayGet < 0) throw new Error("The Mac sent more than it may.");
    connection.socket.write(body, () => {
      connection.taken += body.length;
      if (connection.taken < TAKEN_EVERY) return;
      connection.mayGet += connection.taken;
      connection.send({ op: "taken", bytes: connection.taken });
      connection.taken = 0;
    });
  }

  return {
    receive({ stream, message, end }) {
      const connection = open.get(stream);
      if (connection && message) arrived(connection, message);
      else if (!connection && message?.header.op === "connect" && stream > FILES) connect(stream, message.header.port);
      if (!end) return;
      open.delete(stream);
      connection?.socket.destroySoon();
    },
    // The tunnel is gone, and every stream on it.
    closeAll() {
      const sockets = [...open.values()].map((c) => c.socket);
      open.clear();
      sockets.forEach((s) => s.destroy());
    },
  };
}
