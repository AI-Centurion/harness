// One Noise tunnel to the Mac over the relay's WebSocket: the handshake, then requests and streams on it. The Mac's
// side is src-tauri/src/remote/session.rs. When the socket closes, every request waiting fails and every stream ends;
// the page decides whether to open a new link.
//
// Once a data channel straight to the Mac opens (rtc.js), each side moves onto it: it sends `{"op":"moved"}` on
// stream 0 through the relay, the last frame it sends there, and sends every later frame on the channel. Each side
// reads the channel only after it reads the other's `moved` from the relay, so frames keep their order across the move.
// The Mac's side is src-tauri/src/remote/session/route.rs.
import { Assembler, frames } from "./frames.js";
import { initiate } from "./noise.js";

// Why a link could not open: the Mac refused it, is asking its owner, or was not reachable.
export class Refused extends Error {
  constructor(answer) {
    super(answer.refused ?? answer.message);
    this.asking = !!answer.asking;
  }
}

const json = (bytes) => JSON.parse(new TextDecoder().decode(bytes));

// The stream of the tunnel's own messages; requests are numbered from 1.
const CONTROL = 0;
const MOVED = "moved";
const isOpen = (path) => path.readyState === WebSocket.OPEN || path.readyState === "open";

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

  // Opens the tunnel: gives the link and the Mac's answer, `{ access }`. `ws` is the relay socket, still connecting.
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
    return { link: new Link(ws, cipher), access: answer.access };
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
    for (const plain of frames(stream, message, end)) if (isOpen(out)) out.send(await this.cipher.seal(plain));
  }

  // Takes the open data channel `dc`; `close()` lets go of its connection. Moves this page's frames onto it, after
  // everything already sent, and reads its frames once the Mac says it moved too.
  useDirect(dc, close) {
    if (this.closed || this.direct) return close();
    this.direct = { dc, close };
    dc.onmessage = (e) => (this.receiving = this.receiving.then(() => this.directFrame(new Uint8Array(e.data))));
    dc.onclose = () => (this.reading || this.out === dc ? this.end() : this.dropDirect());
    this.sending = this.sending.then(async () => {
      if (this.direct?.dc !== dc || !isOpen(dc)) return;
      await this.sendNow(CONTROL, { header: { op: MOVED } }, false);
      this.out = dc;
    });
  }

  directFrame(frame) {
    if (this.reading) return this.arrived(frame);
    this.held.push(frame);
  }

  async macMoved() {
    if (!this.direct) return this.end();
    this.reading = true;
    for (const frame of this.held.splice(0)) await this.arrived(frame);
  }

  // The channel closed before either side moved onto it: the tunnel stays on the relay.
  dropDirect() {
    this.direct?.close();
    this.direct = null;
    this.held = [];
  }

  // A stream: `onMessage(header, body)` for each message the Mac sends on it, `onEnd()` once it ends either way.
  stream(header, body, onMessage, onEnd) {
    const stream = this.next++;
    if (this.closed) return void queueMicrotask(onEnd), { send() {}, end() {} };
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
      this.stream(header, body, (h, b) => (answer = { header: h, body: b }), () => (answer ? resolve(answer) : reject(new Error("The link closed."))));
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
