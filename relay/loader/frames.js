// Messages in the tunnel, cut into frames that each fit one Noise message; src-tauri/src/remote/tunnel/frames.rs is
// the Mac's side. A message is a JSON header and a body: `[header length, u32][header][body]`. Each frame's plaintext
// is `[stream, u32][flags, u8][part of the message]`: LAST on the message's last frame, and END too when the stream
// ends with it.
import { concat } from "./window.js";

export const LAST = 1;
export const END = 2;
const PART = 60_000;

export function encode(header, body = new Uint8Array()) {
  const head = new TextEncoder().encode(JSON.stringify(header));
  const len = new Uint8Array(4);
  new DataView(len.buffer).setUint32(0, head.length);
  return concat(len, head, body);
}

function decode(bytes) {
  const len = new DataView(bytes.buffer, bytes.byteOffset).getUint32(0);
  return { header: JSON.parse(new TextDecoder().decode(bytes.subarray(4, 4 + len))), body: bytes.subarray(4 + len) };
}

// The frames' plaintexts for a message (null for none) on `stream`; `end` closes the stream.
export function frames(stream, message, end) {
  const bytes = message ? encode(message.header, message.body) : new Uint8Array();
  const out = [];
  for (let at = 0; at === 0 || at < bytes.length; at += PART) {
    const part = bytes.subarray(at, at + PART);
    const last = at + PART >= bytes.length;
    const head = new Uint8Array(5);
    new DataView(head.buffer).setUint32(0, stream);
    head[4] = last ? LAST | (end ? END : 0) : 0;
    out.push(concat(head, part));
  }
  return out;
}

// Puts frames back together into messages, per stream. Gives null while a message is still arriving, else
// `{ stream, message, end }`, with no message when the stream ended without one.
export class Assembler {
  partial = new Map();

  take(frame) {
    const view = new DataView(frame.buffer, frame.byteOffset);
    const stream = view.getUint32(0);
    const flags = frame[4];
    const parts = this.partial.get(stream) ?? [];
    parts.push(frame.subarray(5));
    if (!(flags & LAST)) return this.partial.set(stream, parts), null;
    this.partial.delete(stream);
    const bytes = concat(...parts);
    const end = !!(flags & END);
    return { stream, message: bytes.length ? decode(bytes) : null, end };
  }
}
