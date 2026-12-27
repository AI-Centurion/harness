import { describe, expect, it } from "vitest";
import { DAILY_BYTES, type Store } from "./daily";
import { b64url, claimText, CLOSE, ID_BYTES, MAX_FRAME, Room, type Peer, type Role } from "./protocol";

type Fake = Peer & { sent: (string | Uint8Array)[]; closedWith?: number };

// The Durable Object's storage, as a Map.
function memoryStore(): Store & { map: Map<string, number> } {
  const map = new Map<string, number>();
  return {
    map,
    get: async (k) => map.get(k),
    put: async (k, v) => void map.set(k, v),
    list: async ({ prefix }) => new Map([...map].filter(([k]) => k.startsWith(prefix))),
    delete: async (keys) => keys.forEach((k) => map.delete(k)),
  };
}

// 2026-07-01 10:00 UTC.
const START = Date.UTC(2026, 6, 1, 10);

function fakeRoom(name: string, storage = memoryStore()) {
  const peers: Fake[] = [];
  let now = START;
  let counter = 0;
  const host = {
    peers: () => peers.filter((p) => p.closedWith === undefined),
    random: (n: number) => Uint8Array.from({ length: n }, () => ++counter),
    now: () => now,
    storage,
  };
  const room = new Room(name, host);
  const join = () => {
    let role: Role | null = null;
    const p: Fake = {
      sent: [],
      send: (d) => p.sent.push(d),
      // As in the Workers runtime, closing from the relay's side does not call room.closed: see `leave`.
      close: (code) => (p.closedWith ??= code),
      role: () => role,
      setRole: (r) => (role = r),
    };
    peers.push(p);
    return p;
  };
  // The other end closes the socket.
  const leave = (p: Fake) => {
    p.closedWith = 1000;
    room.closed(p);
  };
  return { room, join, leave, storage, tick: (ms: number) => (now += ms) };
}

async function macKey() {
  const keys = (await crypto.subtle.generateKey({ name: "Ed25519" }, true, ["sign", "verify"])) as CryptoKeyPair;
  const name = b64url(new Uint8Array(await crypto.subtle.exportKey("raw", keys.publicKey)));
  const sign = async (challenge: string) =>
    b64url(new Uint8Array(await crypto.subtle.sign({ name: "Ed25519" }, keys.privateKey, new TextEncoder().encode(claimText(name, challenge)))));
  return { name, sign };
}

async function claimed(storage = memoryStore()) {
  const key = await macKey();
  const r = fakeRoom(key.name, storage);
  const mac = r.join();
  r.room.macArrived(mac);
  const { challenge } = JSON.parse(mac.sent[0] as string);
  await r.room.message(mac, JSON.stringify({ signature: await key.sign(challenge) }));
  return { ...r, mac, key };
}

function openDevice(r: Awaited<ReturnType<typeof claimed>>) {
  const device = r.join();
  r.room.deviceArrived(device);
  const id = JSON.parse(r.mac.sent.at(-1) as string).open as string;
  return { device, id, idBytes: Uint8Array.from(id.match(/../g)!, (h) => parseInt(h, 16)) };
}

describe("relay room", () => {
  it("lets the Mac claim its room by signing the challenge", async () => {
    const { mac } = await claimed();
    expect(mac.closedWith).toBeUndefined();
    expect(JSON.parse(mac.sent[1] as string)).toEqual({ claimed: true });
  });

  it("refuses a Mac that lacks the room's key", async () => {
    const owner = await macKey();
    const other = await macKey();
    const r = fakeRoom(owner.name);
    const mac = r.join();
    r.room.macArrived(mac);
    const { challenge } = JSON.parse(mac.sent[0] as string);
    await r.room.message(mac, JSON.stringify({ signature: await other.sign(challenge) }));
    expect(mac.closedWith).toBe(CLOSE.refused);
    const device = r.join();
    r.room.deviceArrived(device);
    expect(device.closedWith).toBe(CLOSE.macGone);
  });

  it("refuses a claim that is not a signature", async () => {
    const owner = await macKey();
    const r = fakeRoom(owner.name);
    const mac = r.join();
    r.room.macArrived(mac);
    await r.room.message(mac, new Uint8Array([1, 2, 3]));
    expect(mac.closedWith).toBe(CLOSE.refused);
  });

  it("routes frames between devices and the Mac by device id", async () => {
    const r = await claimed();
    const a = openDevice(r);
    const b = openDevice(r);
    expect(a.id).not.toBe(b.id);

    await r.room.message(a.device, new Uint8Array([7, 8]));
    expect(r.mac.sent.at(-1)).toEqual(Uint8Array.from([...a.idBytes, 7, 8]));

    await r.room.message(r.mac, Uint8Array.from([...b.idBytes, 9]));
    expect(b.device.sent).toEqual([Uint8Array.from([9])]);
    expect(a.device.sent).toEqual([]);
  });

  it("tells the Mac when a device leaves, and drops a device when the Mac asks", async () => {
    const r = await claimed();
    const a = openDevice(r);
    const b = openDevice(r);
    r.leave(a.device);
    expect(JSON.parse(r.mac.sent.at(-1) as string)).toEqual({ closed: a.id });
    await r.room.message(r.mac, JSON.stringify({ close: b.id }));
    expect(b.device.closedWith).toBe(CLOSE.dropped);
  });

  it("closes a device that sends a frame over the size cap", async () => {
    const r = await claimed();
    const a = openDevice(r);
    const before = r.mac.sent.length;
    await r.room.message(a.device, new Uint8Array(MAX_FRAME + 1));
    expect(a.device.closedWith).toBe(CLOSE.tooBig);
    expect(r.mac.sent.slice(before).every((m) => typeof m === "string")).toBe(true);
  });

  it("drops a Mac frame over the size cap", async () => {
    const r = await claimed();
    const a = openDevice(r);
    await r.room.message(r.mac, Uint8Array.from([...a.idBytes, ...new Uint8Array(MAX_FRAME + 1)]));
    expect(a.device.sent).toEqual([]);
    expect(ID_BYTES).toBe(a.idBytes.length);
  });

  it("closes a device when the room goes over its rate limit", async () => {
    const r = await claimed();
    const a = openDevice(r);
    for (let i = 0; i < 1000; i++) await r.room.message(a.device, new Uint8Array(1));
    expect(a.device.closedWith).toBeUndefined();
    await r.room.message(a.device, new Uint8Array(1));
    expect(a.device.closedWith).toBe(CLOSE.tooFast);
  });

  it("refills the rate limit over time", async () => {
    const r = await claimed();
    const a = openDevice(r);
    for (let i = 0; i < 1000; i++) await r.room.message(a.device, new Uint8Array(1));
    r.tick(1000);
    await r.room.message(a.device, new Uint8Array(1));
    expect(a.device.closedWith).toBeUndefined();
  });

  it("closes the devices when the Mac leaves or claims again", async () => {
    const r = await claimed();
    const a = openDevice(r);
    const again = r.join();
    r.room.macArrived(again);
    const { challenge } = JSON.parse(again.sent[0] as string);
    await r.room.message(again, JSON.stringify({ signature: await r.key.sign(challenge) }));
    expect(r.mac.closedWith).toBe(CLOSE.replaced);
    expect(a.device.closedWith).toBe(CLOSE.replaced);
    const b = r.join();
    r.room.deviceArrived(b);
    r.leave(again);
    expect(b.closedWith).toBe(CLOSE.macGone);
  });
});

describe("a GitHub runner's connection", () => {
  function openRunner(r: Awaited<ReturnType<typeof claimed>>) {
    const runner = r.join();
    r.room.deviceArrived(runner, true);
    const notice = JSON.parse(r.mac.sent.at(-1) as string);
    return { runner, notice, id: notice.open as string };
  }

  it("is announced to the Mac as a runner", async () => {
    const r = await claimed();
    const { notice, id } = openRunner(r);
    expect(notice).toEqual({ open: id, runner: true });
  });

  it("has a rate limit of its own", async () => {
    const r = await claimed();
    const { runner } = openRunner(r);
    const { device } = openDevice(r);
    for (let i = 0; i < 1001; i++) await r.room.message(runner, new Uint8Array(1));
    expect(runner.closedWith).toBe(CLOSE.tooFast);
    await r.room.message(device, new Uint8Array(1));
    expect(device.closedWith).toBeUndefined();
  });

  it("cannot be turned into a phone", async () => {
    const r = await claimed();
    const { runner, id } = openRunner(r);
    await r.room.message(r.mac, JSON.stringify({ phone: id, key: "pixel-key" }));
    expect(runner.role()).toEqual({ role: "device", id, runner: true });
  });

  it("has its text messages, such as a claim or a command to the relay, ignored", async () => {
    const r = await claimed();
    const { runner } = openRunner(r);
    const before = r.mac.sent.length;
    await r.room.message(runner, JSON.stringify({ usage: true }));
    await r.room.message(runner, JSON.stringify({ close: "0000000000000000" }));
    expect(r.mac.sent.length).toBe(before);
    expect(runner.sent).toEqual([]);
  });
});

describe("daily quota per phone", () => {
  const admit = (r: Awaited<ReturnType<typeof claimed>>, id: string, key: string) => r.room.message(r.mac, JSON.stringify({ phone: id, key }));
  const usage = async (r: Awaited<ReturnType<typeof claimed>>) => {
    await r.room.message(r.mac, JSON.stringify({ usage: true }));
    return JSON.parse(r.mac.sent.at(-1) as string).usage;
  };
  const midnight = Date.UTC(2026, 6, 2) / 1000;

  it("counts an admitted phone's bytes both ways and reports them with the quota and the next midnight UTC", async () => {
    const r = await claimed();
    const a = openDevice(r);
    await r.room.message(a.device, new Uint8Array(5));
    await admit(r, a.id, "pixel-key");
    await r.room.message(a.device, new Uint8Array(7));
    await r.room.message(r.mac, Uint8Array.from([...a.idBytes, 1, 2, 3]));
    expect(await usage(r)).toEqual({
      quota: DAILY_BYTES,
      resetsAt: midnight,
      devices: [{ device: "pixel-key", bytes: 10, quota: DAILY_BYTES, resetsAt: midnight }],
    });
  });

  it("refuses a phone's frames once it goes over the quota, and turns it away when it comes back", async () => {
    const storage = memoryStore();
    const r = await claimed(storage);
    const a = openDevice(r);
    await admit(r, a.id, "pixel-key");
    storage.map.set("bytes:2026-07-01:pixel-key", DAILY_BYTES - 4);
    await r.room.message(a.device, new Uint8Array(4));
    expect(a.device.closedWith).toBeUndefined();
    const before = r.mac.sent.length;
    await r.room.message(a.device, new Uint8Array(1));
    expect(a.device.closedWith).toBe(CLOSE.overQuota);
    expect(r.mac.sent.length).toBe(before);

    const b = openDevice(r);
    await admit(r, b.id, "pixel-key");
    expect(b.device.closedWith).toBe(CLOSE.overQuota);
  });

  it("starts each phone's count again at midnight UTC, and the count outlives the room", async () => {
    const storage = memoryStore();
    const r = await claimed(storage);
    const a = openDevice(r);
    await admit(r, a.id, "pixel-key");
    await r.room.message(a.device, new Uint8Array(9));
    // The room wakes from hibernation: a new Room on the same storage.
    const again = await claimed(storage);
    expect((await usage(again)).devices).toEqual([{ device: "pixel-key", bytes: 9, quota: DAILY_BYTES, resetsAt: midnight }]);
    again.tick(14 * 60 * 60 * 1000);
    const next = await usage(again);
    expect(next.devices).toEqual([]);
    expect(next.resetsAt).toBe(midnight + 24 * 60 * 60);
    expect([...storage.map.keys()]).toEqual([]);
  });

  it("does not count a device the Mac has not admitted", async () => {
    const r = await claimed();
    const a = openDevice(r);
    await r.room.message(a.device, new Uint8Array(3));
    expect((await usage(r)).devices).toEqual([]);
  });
});
