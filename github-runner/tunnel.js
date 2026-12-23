// One connection to the Mac through the relay: the tunnel a phone's page opens (relay/loader), joined as a runner.
// src-tauri/src/remote/runner.rs is the Mac's side.
import { Assembler, frames } from "../relay/loader/frames.js";
import { initiate } from "../relay/loader/noise.js";

const PING_EVERY = 30_000;

// The Mac has no task on this run: it was stopped or has moved to another.
export class Refused extends Error {}

// Resolves with `{ held, send, close }` once the Mac lets this run in; `held` is how much of each file it has.
// `receive` gets each message in order, and `closed` is called once when the connection ends.
export function openTunnel({ url, macKey, device, hello, receive, closed }) {
  const socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  const assembler = new Assembler();
  let cipher;
  let handshake;
  // Frames are decrypted and sent one at a time, so they keep their order.
  let arriving = Promise.resolve();
  let leaving = Promise.resolve();
  const ping = setInterval(() => socket.readyState === WebSocket.OPEN && socket.send("ping"), PING_EVERY);
  const close = () => socket.close();

  const send = (header, body) => {
    leaving = leaving.then(async () => {
      for (const frame of frames(1, { header, body }, false)) socket.send(await cipher.seal(frame));
    });
    return leaving.catch(close);
  };

  return new Promise((resolve, reject) => {
    const take = async (frame) => {
      if (!cipher) {
        const { payload, cipher: opened } = await handshake.finish(frame);
        const answer = JSON.parse(new TextDecoder().decode(payload));
        if (!answer.held) {
          reject(new Refused(answer.refused));
          return close();
        }
        cipher = opened;
        return resolve({ held: answer.held, send, close });
      }
      const plain = await cipher.open(frame);
      if (!plain) throw new Error("A frame from the Mac did not decrypt.");
      const arrived = assembler.take(plain);
      if (arrived?.message) await receive(arrived.message);
    };
    socket.onopen = async () => {
      handshake = await initiate(device, macKey, new TextEncoder().encode(JSON.stringify(hello)));
      socket.send(handshake.message);
    };
    socket.onmessage = ({ data }) => {
      if (typeof data === "string") return;
      arriving = arriving.then(() => take(new Uint8Array(data))).catch((error) => {
        console.log(`The connection to the Mac failed: ${error.message}`);
        close();
      });
    };
    socket.onclose = () => {
      clearInterval(ping);
      reject(new Error("The connection closed before the Mac answered."));
      closed();
    };
    socket.onerror = () => {};
  });
}
