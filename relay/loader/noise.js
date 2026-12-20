// Noise_IK_25519_AESGCM_SHA256 with this browser as the initiator, on WebCrypto. The Mac's side is
// src-tauri/src/remote/tunnel/noise.rs (snow): the two must stay the same handshake and frame layout.
//
// The browser knows the Mac's static key from the pairing or invite link, so its first message is already encrypted
// to the Mac and proves the browser's own static key. After the handshake each frame carries its nonce in the clear
// (8 bytes, big-endian) before the ciphertext, so frames may arrive out of order over two paths.
import { concat, Window } from "./window.js";

const NAME = "Noise_IK_25519_AESGCM_SHA256";
const subtle = crypto.subtle;
const X25519 = { name: "X25519" };

const sha256 = async (...parts) => new Uint8Array(await subtle.digest("SHA-256", concat(...parts)));
async function hmac(key, ...parts) {
  const k = await subtle.importKey("raw", key, { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return new Uint8Array(await subtle.sign("HMAC", k, concat(...parts)));
}
// Noise's HKDF: two 32-byte outputs.
async function hkdf(ck, ikm) {
  const temp = await hmac(ck, ikm);
  const one = await hmac(temp, [1]);
  return [one, await hmac(temp, one, [2])];
}
async function dh(privateKey, publicBytes) {
  const pub = await subtle.importKey("raw", publicBytes, X25519, true, []);
  return new Uint8Array(await subtle.deriveBits({ name: "X25519", public: pub }, privateKey, 256));
}
// AES-GCM's 12-byte nonce in Noise: 4 zero bytes, then the counter big-endian.
function nonce(n) {
  const iv = new Uint8Array(12);
  new DataView(iv.buffer).setBigUint64(4, BigInt(n));
  return iv;
}
const aesKey = (bytes) => subtle.importKey("raw", bytes, "AES-GCM", false, ["encrypt", "decrypt"]);
const seal = async (key, n, ad, plain) =>
  new Uint8Array(await subtle.encrypt({ name: "AES-GCM", iv: nonce(n), additionalData: ad }, key, plain));
const open = async (key, n, ad, sealed) =>
  new Uint8Array(await subtle.decrypt({ name: "AES-GCM", iv: nonce(n), additionalData: ad }, key, sealed));
export const publicBytes = async (pair) => new Uint8Array(await subtle.exportKey("raw", pair.publicKey));
export const newKeyPair = (extractable = false) => subtle.generateKey(X25519, extractable, ["deriveBits"]);

// The handshake's running hash and chaining key, and the key once one is mixed in.
class Symmetric {
  static async start(macKey) {
    const s = new Symmetric();
    s.h = new TextEncoder().encode(NAME.padEnd(32, "\0"));
    s.ck = s.h;
    await s.mixHash(new Uint8Array()); // the empty prologue
    await s.mixHash(macKey); // IK's pre-message: the Mac's static key
    return s;
  }
  async mixHash(data) {
    this.h = await sha256(this.h, data);
  }
  async mixKey(ikm) {
    const [ck, k] = await hkdf(this.ck, ikm);
    this.ck = ck;
    this.k = await aesKey(k);
    this.n = 0;
  }
  async encryptAndHash(plain) {
    const out = await seal(this.k, this.n++, this.h, plain);
    await this.mixHash(out);
    return out;
  }
  async decryptAndHash(sealed) {
    const out = await open(this.k, this.n++, this.h, sealed);
    await this.mixHash(sealed);
    return out;
  }
}

// The first message, to the Mac whose Noise public key is `macKey`, carrying `payload`. `ephemeral` is for tests only.
export async function initiate(device, macKey, payload, ephemeral) {
  const s = await Symmetric.start(macKey);
  const e = ephemeral ?? (await newKeyPair());
  const ePub = await publicBytes(e);
  await s.mixHash(ePub);
  await s.mixKey(await dh(e.privateKey, macKey));
  const sealedStatic = await s.encryptAndHash(await publicBytes(device));
  await s.mixKey(await dh(device.privateKey, macKey));
  const message = concat(ePub, sealedStatic, await s.encryptAndHash(payload));
  // Reads the Mac's answer: its payload, and the cipher for what follows.
  const finish = async (answer) => {
    const re = answer.subarray(0, 32);
    await s.mixHash(re);
    await s.mixKey(await dh(e.privateKey, re));
    await s.mixKey(await dh(device.privateKey, re));
    const reply = await s.decryptAndHash(answer.subarray(32));
    const [send, receive] = await hkdf(s.ck, new Uint8Array());
    return { payload: reply, cipher: new Cipher(await aesKey(send), await aesKey(receive)) };
  };
  return { message, finish };
}

// Encrypts and decrypts frames after the handshake: `[nonce, u64 big-endian][ciphertext]`.
export class Cipher {
  constructor(send, receive) {
    this.send = send;
    this.receive = receive;
    this.next = 0;
    this.window = new Window();
  }
  async seal(plain) {
    const n = this.next++;
    const head = new Uint8Array(8);
    new DataView(head.buffer).setBigUint64(0, BigInt(n));
    return concat(head, await seal(this.send, n, new Uint8Array(), plain));
  }
  // Null for a frame that does not decrypt, or was seen before.
  async open(frame) {
    if (frame.length < 24) return null;
    const n = new DataView(frame.buffer, frame.byteOffset).getBigUint64(0);
    if (!this.window.fresh(n)) return null;
    try {
      const plain = await open(this.receive, Number(n), new Uint8Array(), frame.subarray(8));
      this.window.mark(n);
      return plain;
    } catch {
      return null;
    }
  }
}
