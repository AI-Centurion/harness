// What a room does with its sockets, apart from the Workers runtime, so the tests run it with fake sockets.
//
// A room belongs to one Mac and is named by the Mac's Ed25519 public key (base64url). The Mac connects, is sent a
// random challenge, and claims the room by signing it; only then can devices join. Each device connection gets an id
// of ID_BYTES random bytes. A device's binary frames reach the Mac with its id in front; the Mac's binary frames start
// with the id of the device they go to, which gets the rest. The frames are end-to-end encrypted between the page and
// the Mac (relay/loader/noise.js): the relay only counts and forwards them.
//
// Text messages from the relay to the Mac: {"challenge"}, {"claimed":true}, {"open":id}, {"closed":id}. From the
// Mac: {"signature"} answering the challenge, {"close":id} to drop a device.

import { RoomLimits } from "./limits";

// Under the 1 MiB a Workers WebSocket message may hold; a tunnel frame is at most 64 KiB and its id.
export const MAX_FRAME = 128 * 1024;
export const ID_BYTES = 8;
export const MAX_DEVICES = 64;
// A room name: 32 bytes of Ed25519 public key in base64url, without padding.
export const ROOM_NAME = /^[A-Za-z0-9_-]{43}$/;

// Close codes the page and the Mac act on (relay/loader/link.js, src-tauri/src/remote/relay_link.rs).
export const CLOSE = {
  replaced: 4000,
  macGone: 4004,
  dropped: 4003,
  tooBig: 4009,
  tooFast: 4029,
  full: 4013,
  refused: 4001,
} as const;

export type Role = { role: "claiming"; challenge: string } | { role: "mac" } | { role: "device"; id: string };

// One accepted WebSocket.
export interface Peer {
  send(data: string | Uint8Array): void;
  close(code: number, reason: string): void;
  role(): Role | null;
  setRole(role: Role): void;
}

export interface Host {
  // Every socket accepted in this room and not closed.
  peers(): Peer[];
  random(bytes: number): Uint8Array;
  now(): number;
}

export const b64url = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
export const fromB64url = (s: string) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
const hex = (bytes: Uint8Array) => Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");

// What the Mac signs to claim `room`; src-tauri/src/remote/relay_link.rs builds the same text.
export const claimText = (room: string, challenge: string) => `harness-relay-claim:${room}:${challenge}`;

export async function verifyClaim(room: string, challenge: string, signature: string): Promise<boolean> {
  try {
    const key = await crypto.subtle.importKey("raw", fromB64url(room), { name: "Ed25519" }, false, ["verify"]);
    return await crypto.subtle.verify({ name: "Ed25519" }, key, fromB64url(signature), new TextEncoder().encode(claimText(room, challenge)));
  } catch {
    return false;
  }
}

export class Room {
  private limits: RoomLimits;

  constructor(
    private name: string,
    private host: Host,
  ) {
    this.limits = new RoomLimits(host.now());
  }

  private with(role: Role["role"]) {
    return this.host.peers().filter((p) => p.role()?.role === role);
  }

  private mac() {
    return this.with("mac")[0];
  }

  private device(id: string) {
    return this.with("device").find((p) => (p.role() as { id: string }).id === id);
  }

  macArrived(peer: Peer) {
    const challenge = b64url(this.host.random(32));
    peer.setRole({ role: "claiming", challenge });
    peer.send(JSON.stringify({ challenge }));
  }

  deviceArrived(peer: Peer) {
    if (!this.mac()) return peer.close(CLOSE.macGone, "The Mac is not connected to the relay.");
    if (this.with("device").length >= MAX_DEVICES) return peer.close(CLOSE.full, "Too many devices are connected.");
    const id = hex(this.host.random(ID_BYTES));
    peer.setRole({ role: "device", id });
    this.mac()?.send(JSON.stringify({ open: id }));
  }

  async message(peer: Peer, data: string | Uint8Array) {
    const role = peer.role();
    if (role?.role === "claiming") return this.claim(peer, role.challenge, data);
    if (role?.role === "mac") return this.fromMac(data);
    if (role?.role === "device") return this.fromDevice(peer, role.id, data);
  }

  private async claim(peer: Peer, challenge: string, data: string | Uint8Array) {
    const signature = typeof data === "string" ? parse(data)?.signature : undefined;
    if (typeof signature !== "string" || !(await verifyClaim(this.name, challenge, signature)))
      return peer.close(CLOSE.refused, "That Mac does not hold this room's key.");
    // A new connection from the Mac takes over: its sessions with the devices are gone, so they reconnect.
    for (const p of this.host.peers()) if (p !== peer && p.role()?.role !== "claiming") p.close(CLOSE.replaced, "The Mac connected again.");
    peer.setRole({ role: "mac" });
    peer.send(JSON.stringify({ claimed: true }));
  }

  private fromMac(data: string | Uint8Array) {
    if (typeof data === "string") {
      const close = parse(data)?.close;
      if (typeof close === "string") this.device(close)?.close(CLOSE.dropped, "The Mac closed this connection.");
      return;
    }
    if (data.length <= ID_BYTES || data.length > MAX_FRAME + ID_BYTES) return;
    this.device(hex(data.subarray(0, ID_BYTES)))?.send(data.subarray(ID_BYTES));
  }

  private fromDevice(peer: Peer, id: string, data: string | Uint8Array) {
    if (typeof data === "string") return;
    if (data.length > MAX_FRAME) return peer.close(CLOSE.tooBig, "That frame is too large.");
    if (!this.limits.allow(data.length, this.host.now())) return peer.close(CLOSE.tooFast, "Too much traffic for this room.");
    const mac = this.mac();
    if (!mac) return peer.close(CLOSE.macGone, "The Mac is not connected to the relay.");
    const frame = new Uint8Array(ID_BYTES + data.length);
    frame.set(Uint8Array.from(id.match(/../g)!, (h) => parseInt(h, 16)));
    frame.set(data, ID_BYTES);
    mac.send(frame);
  }

  closed(peer: Peer) {
    const role = peer.role();
    if (role?.role === "device") this.mac()?.send(JSON.stringify({ closed: role.id }));
    if (role?.role === "mac") for (const d of this.with("device")) d.close(CLOSE.macGone, "The Mac left the relay.");
  }
}

function parse(text: string): Record<string, unknown> | undefined {
  try {
    const v = JSON.parse(text);
    return v && typeof v === "object" ? v : undefined;
  } catch {
    return undefined;
  }
}
