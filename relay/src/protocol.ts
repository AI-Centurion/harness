// What a room does with its sockets, apart from the Workers runtime, so the tests run it with fake sockets.
//
// A room belongs to one Mac and is named by the Mac's Ed25519 public key (base64url). The Mac connects, is sent a
// random challenge, and claims the room by signing it; only then can devices join. Each device connection gets an id
// of ID_BYTES random bytes. A device's binary frames reach the Mac with its id in front; the Mac's binary frames start
// with the id of the device they go to, which gets the rest. The frames are end-to-end encrypted between the page and
// the Mac (relay/loader/noise.js): the relay only counts and forwards them.
//
// A GitHub runner doing one task joins apart from the devices, and the Mac is told so ({"open":id,"runner":true}): it
// gives such a connection only that task's messages, never what a phone may do.
//
// Text messages from the relay to the Mac: {"challenge"}, {"claimed":true}, {"open":id}, {"closed":id}, and
// {"usage":Usage} (daily.ts) answering {"usage":true}. From the Mac: {"signature"} answering the challenge, {"close":id} to drop a
// device, and {"phone":id,"key"} once a device has got in, naming the phone key it proved it holds. From then on the
// relay counts that connection's bytes, both ways, against the phone's daily quota (daily.ts).

import { DailyBytes, type Store } from "./daily";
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
  overQuota: 4030,
} as const;

const OVER_QUOTA = "This phone has used the relay's daily allowance. It resets at midnight UTC.";

// `phone`: the key the Mac admitted the device by, once it has.
export type Role = { role: "claiming"; challenge: string } | { role: "mac" } | { role: "device"; id: string; phone?: string; runner?: boolean };
type DeviceRole = Extract<Role, { role: "device" }>;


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
  storage: Store;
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
  // Each runner's own, by connection id: a server's large file does not use up what the phones may send.
  private runnerLimits = new Map<string, RoomLimits>();
  private daily: DailyBytes;

  constructor(
    private name: string,
    private host: Host,
  ) {
    this.limits = new RoomLimits(host.now());
    this.daily = new DailyBytes(host.storage);
  }

  private limitsOf({ id, runner }: DeviceRole) {
    if (!runner) return this.limits;
    const limits = this.runnerLimits.get(id) ?? new RoomLimits(this.host.now());
    this.runnerLimits.set(id, limits);
    return limits;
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

  deviceArrived(peer: Peer, runner = false) {
    if (!this.mac()) return peer.close(CLOSE.macGone, "The Mac is not connected to the relay.");
    if (this.with("device").length >= MAX_DEVICES) return peer.close(CLOSE.full, "Too many devices are connected.");
    const id = hex(this.host.random(ID_BYTES));
    peer.setRole(runner ? { role: "device", id, runner } : { role: "device", id });
    this.mac()?.send(JSON.stringify(runner ? { open: id, runner } : { open: id }));
  }

  async message(peer: Peer, data: string | Uint8Array) {
    const role = peer.role();
    if (role?.role === "claiming") return this.claim(peer, role.challenge, data);
    if (role?.role === "mac") return this.fromMac(peer, data);
    if (role?.role === "device") return this.fromDevice(peer, role, data);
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

  private async fromMac(mac: Peer, data: string | Uint8Array) {
    if (typeof data === "string") return this.macSaid(mac, parse(data) ?? {});
    if (data.length <= ID_BYTES || data.length > MAX_FRAME + ID_BYTES) return;
    const device = this.device(hex(data.subarray(0, ID_BYTES)));
    if (device && (await this.counted(device, data.length - ID_BYTES))) device.send(data.subarray(ID_BYTES));
  }

  private async macSaid(mac: Peer, msg: Record<string, unknown>) {
    if (typeof msg.close === "string") this.device(msg.close)?.close(CLOSE.dropped, "The Mac closed this connection.");
    if (typeof msg.phone === "string" && typeof msg.key === "string") await this.admitted(msg.phone, msg.key);
    if (msg.usage === true) mac.send(JSON.stringify({ usage: await this.daily.report(this.host.now()) }));
  }

  // The Mac let the device in by its phone key: its bytes count against that phone's quota from now on.
  private async admitted(id: string, phone: string) {
    const device = this.device(id);
    // A runner is no phone, whatever key it holds.
    if (!device || (device.role() as DeviceRole).runner) return;
    if (await this.daily.over(phone, this.host.now())) return device.close(CLOSE.overQuota, OVER_QUOTA);
    device.setRole({ role: "device", id, phone });
  }

  // Counts `n` bytes to or from the device's phone; false, having closed the device, once that goes over its quota.
  private async counted(device: Peer, n: number): Promise<boolean> {
    const phone = (device.role() as DeviceRole).phone;
    if (!phone || (await this.daily.add(phone, n, this.host.now()))) return true;
    device.close(CLOSE.overQuota, OVER_QUOTA);
    return false;
  }

  private async fromDevice(peer: Peer, role: DeviceRole, data: string | Uint8Array) {
    if (typeof data === "string") return;
    if (data.length > MAX_FRAME) return peer.close(CLOSE.tooBig, "That frame is too large.");
    if (!this.limitsOf(role).allow(data.length, this.host.now())) return peer.close(CLOSE.tooFast, "Too much traffic for this room.");
    const mac = this.mac();
    if (!mac) return peer.close(CLOSE.macGone, "The Mac is not connected to the relay.");
    if (!(await this.counted(peer, data.length))) return;
    const frame = new Uint8Array(ID_BYTES + data.length);
    frame.set(Uint8Array.from(role.id.match(/../g)!, (h) => parseInt(h, 16)));
    frame.set(data, ID_BYTES);
    mac.send(frame);
  }

  closed(peer: Peer) {
    const role = peer.role();
    if (role?.role === "device") {
      this.runnerLimits.delete(role.id);
      this.mac()?.send(JSON.stringify({ closed: role.id }));
    }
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
