// The WebSockets of the server's pages (page.js), each on a stream of the tunnel. src-tauri/src/remote/phone_servers/socket.rs
// is the Mac's side.
const TAKEN_EVERY = 128 * 1024;
const LOST = 1006;

// Opens a WebSocket at `path` of the server. `on` has open(protocol), message(text or bytes) and close(code, reason,
// clean). Gives send(text or bytes) and close(code, reason).
export function openSocket(mac, cookies, path, protocols, on) {
  let taken = 0;
  let closed = false;
  const close = (code, reason, clean) => {
    if (closed) return;
    closed = true;
    on.close(code, reason, clean);
  };
  let stream;
  const arrived = (header, body) => {
    if (header.error) return close(LOST, "", false);
    if (header.open) return on.open(header.protocol);
    if (header.close) return close(header.close, header.reason, true);
    taken += body.length;
    if (taken >= TAKEN_EVERY) {
      stream.send({ taken });
      taken = 0;
    }
    on.message(header.text ? new TextDecoder().decode(body) : body);
  };
  const opened = mac.stream({ op: "socket", path, protocols: protocols.join(", "), cookie: cookies.header(path) }, arrived, () => close(LOST, "", false));
  opened.then((s) => (stream = s));
  return {
    send(data) {
      const text = typeof data === "string";
      stream?.send(text ? { text: true } : {}, text ? new TextEncoder().encode(data) : data);
    },
    // The server answers with its own close, or the stream ends.
    close: (code = 1000, reason = "") => opened.then((s) => s.send({ close: code, reason })),
  };
}
