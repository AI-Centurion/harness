// One Noise tunnel to the Mac over the relay's WebSocket: the handshake, then requests and streams on it. The Mac's
// side is src-tauri/src/remote/session.rs. When the socket closes, every request waiting fails and every stream ends;
// the page decides whether to open a new link.
//
// Once a data channel straight to the Mac opens (rtc.js), the link moves onto it (move.js).
import { Assembler, frames } from "./frames.js";
import { CONTROL, isOpen, MOVED, moving } from "./move.js";
import { initiate } from "./noise.js";
import { RelayPace } from "./pace.js";

// Why a link could not open: the Mac refused it, is asking its owner, or was not reachable.
export class Refused extends Error {
  constructor(answer) {
    super(answer.refused ?? answer.message);
    this.asking = !!answer.asking;
  }
}

const json = (bytes) => JSON.parse(new TextDecoder().decode(bytes));

export class Link {
  streams = new Map(); // stream → { message(header, body), end() }
  next = 1;
  closed = false;
  onclose = () => {};
  // The data channel straight to the Mac, once it is open: `{ dc, close() }`.
  direct = null;
  // Whether the Mac moved onto the channel, and the channel's frames that came before it said so.
  reading = false;
  held = [];
  pace = new RelayPace();

  // Opens the tunnel: gives the link, its access and the Mac's whole answer. `ws` is the relay socket, still connecting.
  static async open(ws, device, macKey, hello) {
    ws.binaryType = "arraybuffer";
    await new Promise((resolve, reject) => {
      ws.onopen = resolve;
      ws.onclose = (e) => reject(new Error(e.reason || "The relay could not be reached."));
    });
    const { message, finish } = await initiate(device, macKey, new TextEncoder().encode(JSON.stringify(hello)));
    ws.send(message);
    const second = await new Promise((resolve, reject) => {
      ws.onmessage = (e) => resolve(new Uint8Array(e.data));
      ws.onclose = (e) => reject(new Error(e.reason || "The Mac did not answer."));
    });
    const { payload, cipher } = await finish(second);
    const answer = json(payload);
    if (!answer.access) throw (ws.close(), new Refused(answer));
    return { link: new Link(ws, cipher), access: answer.access, answer };
  }

  constructor(ws, cipher) {
    this.ws = ws;
    // Where this page's frames go: the relay socket, then the data channel once this page moved.
    this.out = ws;
    this.cipher = cipher;
    this.assembler = new Assembler();
    // Sealing and opening are asynchronous: each waits for the one before, so frames keep their order.
    this.sending = Promise.resolve();
    this.receiving = Promise.resolve();
    ws.onmessage = (e) => (this.receiving = this.receiving.then(() => this.arrived(new Uint8Array(e.data))));
    ws.onclose = () => this.end();
  }

  async arrived(frame) {
    const plain = await this.cipher.open(frame);
    if (!plain) return;
    const got = this.assembler.take(plain);
    if (!got) return;
    if (got.stream === CONTROL) return got.message?.header.op === MOVED && this.macMoved();
    const s = this.streams.get(got.stream);
    if (got.message) s?.message(got.message.header, got.message.body);
    if (got.end) this.streams.delete(got.stream), s?.end();
  }

  send(stream, message, end) {
    this.sending = this.sending.then(() => this.sendNow(stream, message, end));
  }

  async sendNow(stream, message, end) {
    const out = this.out;
    for (const plain of frames(stream, message, end)) {
      const wait = out === this.ws ? this.pace.wait(plain.length) : 0;
      if (wait) await new Promise((resolve) => setTimeout(resolve, wait));
      if (isOpen(out)) out.send(await this.cipher.seal(plain));
    }
  }

  // A stream: `onMessage(header, body)` for each message the Mac sends on it, `onEnd()` once it ends either way.
  stream(header, body, onMessage, onEnd) {
    const stream = this.next++;
    if (this.closed) return (void queueMicrotask(onEnd), { send() {}, end() {} });
    this.streams.set(stream, { message: onMessage, end: onEnd });
    this.send(stream, { header, body }, false);
    return {
      send: (h, b) => this.streams.has(stream) && this.send(stream, { header: h, body: b }, false),
      end: () => this.streams.delete(stream) && this.send(stream, null, true),
    };
  }

  // One request and its answer: `{ header, body }`. Fails when the link closes first.
  request(header, body) {
    return new Promise((resolve, reject) => {
      let answer;
      this.stream(
        header,
        body,
        (h, b) => (answer = { header: h, body: b }),
        () => (answer ? resolve(answer) : reject(new Error("The link closed."))),
      );
    });
  }

  end() {
    if (this.closed) return;
    this.closed = true;
    this.ws.close();
    this.direct?.close();
    for (const s of this.streams.values()) s.end();
    this.streams.clear();
    this.onclose();
  }
}

Object.assign(Link.prototype, moving);
