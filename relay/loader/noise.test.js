import { describe, expect, it } from "vitest";
import vector from "../test/noise-vector.json";
import { Cipher, initiate, publicBytes } from "./noise.js";
import { Window } from "./window.js";

const hex = (b) => Buffer.from(b).toString("hex");
const bytes = (h) => new Uint8Array(Buffer.from(h, "hex"));
// A fixed X25519 key pair: PKCS#8 is a fixed prefix and the 32 private bytes.
async function fixed(fill) {
  const der = bytes("302e020100300506032b656e04220420" + hex(new Uint8Array(32).fill(fill)));
  const privateKey = await crypto.subtle.importKey("pkcs8", der, { name: "X25519" }, true, ["deriveBits"]);
  const { x } = await crypto.subtle.exportKey("jwk", privateKey);
  const publicKey = await crypto.subtle.importKey("jwk", { kty: "OKP", crv: "X25519", x }, { name: "X25519" }, true, []);
  return { privateKey, publicKey };
}
const text = (b) => new TextDecoder().decode(b);

describe("the browser's Noise handshake", () => {
  it("makes the same messages as snow on the Mac", async () => {
    const device = await fixed(1);
    expect(hex(await publicBytes(device))).toBe(vector.device);
    const hello = new TextEncoder().encode('{"name":"Pixel"}');
    const { message, finish } = await initiate(device, bytes(vector.mac), hello, await fixed(2));
    expect(hex(message)).toBe(vector.first);
    const { payload, cipher } = await finish(bytes(vector.second));
    expect(text(payload)).toBe('{"access":"full"}');
    expect(text(await cipher.open(bytes(vector.frame)))).toBe("ping");
  });

  it("refuses an answer from a Mac without the key", async () => {
    const { finish } = await initiate(await fixed(1), bytes(vector.mac), new Uint8Array(), await fixed(2));
    const second = bytes(vector.second);
    second[40] ^= 1;
    await expect(finish(second)).rejects.toThrow();
  });
});

describe("frames after the handshake", () => {
  const pair = async () => {
    const key = await crypto.subtle.importKey("raw", new Uint8Array(32).fill(7), "AES-GCM", false, ["encrypt", "decrypt"]);
    return [new Cipher(key, key), new Cipher(key, key)];
  };

  it("open out of order, once each", async () => {
    const [a, b] = await pair();
    const one = await a.seal(new Uint8Array([1]));
    const two = await a.seal(new Uint8Array([2]));
    expect(await b.open(two)).toEqual(new Uint8Array([2]));
    expect(await b.open(one)).toEqual(new Uint8Array([1]));
    expect(await b.open(one)).toBeNull();
  });

  it("refuses a frame that was changed or cut short", async () => {
    const [a, b] = await pair();
    const frame = await a.seal(new Uint8Array([1, 2, 3]));
    expect(await b.open(frame.subarray(0, 10))).toBeNull();
    frame[12] ^= 1;
    expect(await b.open(frame)).toBeNull();
  });
});

describe("the replay window", () => {
  it("forgets nonces older than 1024", () => {
    const w = new Window();
    w.mark(5n);
    expect(w.fresh(5n)).toBe(false);
    expect(w.fresh(4n)).toBe(true);
    w.mark(1029n);
    expect(w.fresh(5n)).toBe(false);
    expect(w.fresh(6n)).toBe(true);
    expect(w.seen.size).toBe(1);
  });
});
