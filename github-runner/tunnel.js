// One connection to the Mac: the tunnel a phone's page opens (relay/loader), joined as a runner. It starts through the
// relay, and its frames go straight to the Mac while there is a direct link (rtc.js), without losing or reordering any
// (two-paths.js). src-tauri/src/remote/runner.rs is the Mac's side.
import { Assembler, frames } from "../relay/loader/frames.js";
import { initiate } from "../relay/loader/noise.js";
import { RelayPace } from "../relay/loader/pace.js";
import { FairQueue } from "./sending.js";
import { Arriving, Unconfirmed } from "./two-paths.js";

const PING_EVERY = 30_000;
// The stream of the tunnel's own messages, and that of the task's files. The Mac opens the others (connections.js).
export const CONTROL = 0;
export const FILES = 1;
// How much may wait in a path's own buffer before more is sent to it.
const MOST_BUFFERED = 1024 * 1024;
const CONFIRM_EVERY = 64;
const CONFIRM_WITHIN = 250;

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// The Mac has no task on this run: it was stopped or has moved to another.
export class Refused extends Error {}

export class Tunnel {
  arriving = new Arriving();
  unconfirmed = new Unconfirmed();
  assembler = new Assembler();
  queue = new FairQueue();
  pace = new RelayPace();
  direct = null;
  // Sealed frames a direct link may have lost, to go through the relay before any other.
  again = [];
  // How many frames came over the direct link since the Mac was last told.
  toConfirm = 0;
  sending = false;

  constructor(socket, cipher, answer, receive) {
    Object.assign(this, { socket, cipher, answer, receive });
    this.confirming = setInterval(() => this.confirm(), CONFIRM_WITHIN);
  }

  close = () => this.socket.close();

  // Sends a message on `stream`, after those already waiting on it; `end` closes the stream, with no `header` or after it.
  send = (header, body, { stream = FILES, end = false } = {}) => {
    this.queue.add(stream, { message: header ? { header, body } : null, end });
    this.startSending();
  };

  startSending() {
    if (!this.sending) this.sendAll().catch(this.close);
  }

  async sendAll() {
    this.sending = true;
    try {
      for (let next; this.again.length || (next = this.queue.take()); ) {
        await this.sendAgain();
        if (!next) continue;
        for (const plain of frames(next.stream, next.message, next.end)) {
          await this.room(plain.length);
          this.transmit(await this.cipher.seal(plain));
        }
        next = undefined;
      }
    } finally {
      this.sending = false;
    }
  }

  async sendAgain() {
    while (this.again.length) {
      const frame = this.again.shift();
      await pause(this.pace.wait(frame.length));
      this.socket.send(frame);
    }
  }

  // Waits until the path in use takes a frame of `bytes`.
  async room(bytes) {
    if (!this.direct) await pause(this.pace.wait(bytes));
    while (this.direct ? this.direct.bufferedAmount() > MOST_BUFFERED : this.socket.bufferedAmount > MOST_BUFFERED) await pause(2);
  }

  transmit(frame) {
    if (!this.direct) return this.socket.send(frame);
    this.unconfirmed.add(frame);
    if (!this.direct.send(frame)) this.loseDirect(true);
  }

  async arrived(frame, direct) {
    for (const ready of this.arriving.take(frame)) {
      const plain = await this.cipher.open(ready);
      if (!plain) throw new Error("A frame from the Mac did not decrypt.");
      const arrived = this.assembler.take(plain);
      const confirms = arrived?.stream === CONTROL && arrived.message?.header.op === "received";
      if (direct && !confirms && ++this.toConfirm >= CONFIRM_EVERY) this.confirm();
      if (!arrived) continue;
      if (arrived.stream === CONTROL && this.controlled(arrived.message?.header)) continue;
      await this.receive(arrived);
    }
  }

  // Acts on the Mac's messages about the two paths; false for any other.
  controlled(header) {
    if (header?.op === "received") this.unconfirmed.confirmed(header.upTo);
    else if (header?.op === "direct lost") this.loseDirect(false);
    else return false;
    return true;
  }

  confirm() {
    if (!this.toConfirm) return;
    this.toConfirm = 0;
    this.send({ op: "received", upTo: this.arriving.next }, undefined, { stream: CONTROL });
  }

  // From now on frames go over `direct`: `{ send(frame), bufferedAmount(), close() }`.
  useDirect(direct) {
    this.direct = direct;
  }

  // Back to the relay, with every frame the direct link may have lost sent again; `tell` the Mac when it may not know.
  loseDirect(tell) {
    if (!this.direct) return;
    const { direct } = this;
    this.direct = null;
    direct.close();
    if (this.socket.readyState !== WebSocket.OPEN) return;
    this.again.push(...this.unconfirmed.takeAll());
    if (tell) this.send({ op: "direct lost" }, undefined, { stream: CONTROL });
    this.startSending();
  }

  ended() {
    clearInterval(this.confirming);
    this.direct?.close();
    this.direct = null;
  }
}

export const relayAddress = ({ RELAY_ORIGIN, ROOM }) => `${RELAY_ORIGIN.replace(/^http/, "ws")}/r/${ROOM}/runner`;

// Resolves with the tunnel once the Mac lets this run in; its `answer` is what the Mac said. `receive` gets each
// `{ stream, message, end }` in order, and `closed` is called once when the connection ends.
export function openTunnel({ url, macKey, device, hello, receive, closed }) {
  const socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  let tunnel;
  let handshake;
  // Frames are decrypted one at a time.
  let arriving = Promise.resolve();
  const ping = setInterval(() => socket.readyState === WebSocket.OPEN && socket.send("ping"), PING_EVERY);

  return new Promise((resolve, reject) => {
    const take = async (frame, direct) => {
      if (tunnel) return tunnel.arrived(frame, direct);
      const { payload, cipher } = await handshake.finish(frame);
      const answer = JSON.parse(new TextDecoder().decode(payload));
      if (!answer.held && !answer.replaced) {
        reject(new Refused(answer.refused));
        return socket.close();
      }
      tunnel = new Tunnel(socket, cipher, answer, receive);
      // A frame that came over the direct link.
      tunnel.directFrame = (direct) => arrive(direct, true);
      resolve(tunnel);
    };
    const arrive = (frame, direct) => {
      arriving = arriving.then(() => take(frame, direct)).catch((error) => {
        console.log(`The connection to the Mac failed: ${error.message}`);
        socket.close();
      });
    };
    socket.onopen = async () => {
      handshake = await initiate(device, macKey, new TextEncoder().encode(JSON.stringify(hello)));
      socket.send(handshake.message);
    };
    socket.onmessage = ({ data }) => typeof data !== "string" && arrive(new Uint8Array(data), false);
    socket.onclose = () => {
      clearInterval(ping);
      tunnel?.ended();
      reject(new Error("The connection closed before the Mac answered."));
      closed();
    };
    socket.onerror = () => {};
  });
}
