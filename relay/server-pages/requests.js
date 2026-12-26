// Answers the service worker's requests for the server's pages, through the tunnel. For each, the worker sends a port:
// this page answers on it `{ status, headers }`, then `{ bytes }` for each part of the body, then `{ end: true }`, or
// `{ error }`. The worker sends `{ taken }` as the browser takes the parts, and `{ cancel: true }`.
// src-tauri/src/remote/phone_servers/request.rs is the Mac's side.
import { pageAnswer } from "./answers.js";

const PART = 32 * 1024;
// How much of a request's body may be on its way to the server.
const WINDOW = 512 * 1024;

export function answerRequests(mac, cookies) {
  navigator.serviceWorker.addEventListener("message", (e) => {
    if (e.data?.request && e.ports[0]) carry(mac, cookies, e.data.request, e.ports[0]);
  });
}

// Tells the worker to send requests to this page, and waits until it will.
export function showThisPage(registration) {
  const { port1, port2 } = new MessageChannel();
  const told = new Promise((resolve) => (port1.onmessage = resolve));
  registration.active.postMessage({ showing: true }, [port2]);
  return told;
}

export async function carry(mac, cookies, request, port) {
  let answer;
  let ended = false;
  let cancelled = false;
  const upload = request.body ? new Upload(new Uint8Array(request.body)) : null;
  const finish = (last) => {
    if (ended) return;
    ended = true;
    port.postMessage(last);
  };
  const arrived = (header, body) => {
    if (header.error) return finish({ error: header.error });
    if (header.taken) return upload?.taken(header.taken);
    if (!header.status) {
      const bytes = answer.body(body);
      return bytes.length && port.postMessage({ bytes });
    }
    cookies.received(header.headers, request.path);
    answer = pageAnswer(header, request.navigates);
    port.postMessage(answer.head);
  };
  const stream = await mac.stream(ask(request, cookies), arrived, () => finish(answer ? { end: true } : { error: "Your Mac could not be reached." }));
  if (cancelled) return stream.end();
  port.onmessage = ({ data }) => {
    if (data.cancel) return (cancelled = ended = true), stream.end();
    if (data.taken) stream.send({ taken: data.taken });
  };
  upload?.start(stream);
}

function ask({ method, path, headers, body, sendsCookies }, cookies) {
  const cookie = sendsCookies ? cookies.header(path) : "";
  const length = body ? [["content-length", String(body.byteLength)]] : [];
  return { op: "request", method, path, headers: [...headers, ["user-agent", navigator.userAgent], ...length, ...(cookie ? [["cookie", cookie]] : [])], body: !!body };
}

// A request's body on its way, in parts, a window at a time.
class Upload {
  at = 0;
  allowed = WINDOW;

  constructor(bytes) {
    this.bytes = bytes;
  }

  start(stream) {
    this.stream = stream;
    if (!this.bytes.length) return stream.send({ last: true });
    this.sendMore();
  }

  taken(bytes) {
    this.allowed += bytes;
    this.sendMore();
  }

  sendMore() {
    while (this.at < this.bytes.length && this.allowed > 0) {
      const part = this.bytes.subarray(this.at, this.at + Math.min(PART, this.allowed));
      this.at += part.length;
      this.allowed -= part.length;
      this.stream.send({ last: this.at === this.bytes.length }, part);
    }
  }
}
