// The direct link to the Mac: a WebRTC data channel that carries the tunnel's sealed frames past the relay
// (src-tauri/src/remote/rtc.rs answers). Without one, or when it drops, the tunnel stays on the relay and this tries
// again later.
import { CONTROL } from "./tunnel.js";
import { STUN_SERVERS } from "./public-port.js";

const FIRST_RETRY = 15_000;
const LAST_RETRY = 5 * 60_000;
const GONE = ["disconnected", "failed", "closed"];
// A sealed frame holds at most 60 029 bytes (relay/loader/frames.js).
const MAX_MESSAGE = 65_536;

async function loadLibrary() {
  const { default: library } = await import("node-datachannel");
  // It would print addresses, and the log of a public repository is public.
  library.initLogger("Fatal", () => {});
  return library;
}

// Keeps a direct link for `tunnel` until it closes. `answered` takes the Mac's answer to an offer.
export function directLink(tunnel, load = loadLibrary) {
  let peer;
  let timer;
  let ended = false;
  let retry = FIRST_RETRY;

  function drop(which) {
    if (which !== peer || ended) return;
    peer = undefined;
    tunnel.loseDirect(true);
    // Not from inside the library's own callback.
    setTimeout(() => which.close(), 0);
    timer = setTimeout(() => offer().catch(() => {}), retry);
    retry = Math.min(retry * 2, LAST_RETRY);
  }

  async function offer() {
    const library = await load();
    if (ended) return;
    const [host, port] = STUN_SERVERS[0];
    const offered = new library.PeerConnection("runner", { iceServers: [`stun:${host}:${port}`], maxMessageSize: MAX_MESSAGE });
    peer = offered;
    offered.onStateChange((state) => GONE.includes(state) && drop(offered));
    offered.onGatheringStateChange((state) => {
      if (state === "complete" && offered === peer) tunnel.send({ op: "rtc", sdp: offered.localDescription().sdp }, undefined, { stream: CONTROL });
    });
    const channel = offered.createDataChannel("tunnel");
    channel.onMessage((frame) => typeof frame !== "string" && tunnel.directFrame(new Uint8Array(frame)));
    channel.onClosed(() => drop(offered));
    channel.onOpen(() => {
      if (offered !== peer) return;
      retry = FIRST_RETRY;
      tunnel.useDirect({
        send: (frame) => trySend(channel, frame),
        bufferedAmount: () => (channel.isOpen() ? channel.bufferedAmount() : 0),
        close: () => drop(offered),
      });
    });
  }

  offer().catch(() => {});
  return {
    // An answer the library refuses ends this try only, and its error, which may hold addresses, is not printed.
    answered(sdp) {
      try {
        peer?.setRemoteDescription(sdp, "answer");
      } catch {
        drop(peer);
      }
    },
    end() {
      ended = true;
      clearTimeout(timer);
      peer?.close();
    },
  };
}

// False once the channel takes no more frames.
function trySend(channel, frame) {
  try {
    if (!channel.isOpen()) return false;
    channel.sendMessageBinary(frame);
    return true;
  } catch {
    return false;
  }
}
