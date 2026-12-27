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
  const link = { tunnel, load, peer: undefined, timer: undefined, ended: false, retry: FIRST_RETRY };
  makeOffer(link).catch(() => {});
  return {
    // An answer the library refuses ends this try only, and its error, which may hold addresses, is not printed.
    answered: (sdp) => takeAnswer(link, sdp),
    end: () => endLink(link),
  };
}

function dropPeer(link, which) {
  if (which !== link.peer || link.ended) return;
  link.peer = undefined;
  link.tunnel.loseDirect(true);
  // Not from inside the library's own callback.
  setTimeout(() => which.close(), 0);
  link.timer = setTimeout(() => makeOffer(link).catch(() => {}), link.retry);
  link.retry = Math.min(link.retry * 2, LAST_RETRY);
}

async function makeOffer(link) {
  const library = await link.load();
  if (link.ended) return;
  const offered = makePeer(library);
  link.peer = offered;
  watchPeer(link, offered);
  watchChannel(link, offered, offered.createDataChannel("tunnel"));
}

function makePeer(library) {
  const [host, port] = STUN_SERVERS[0];
  return new library.PeerConnection("runner", { iceServers: [`stun:${host}:${port}`], maxMessageSize: MAX_MESSAGE });
}

function watchPeer(link, offered) {
  offered.onStateChange((state) => GONE.includes(state) && dropPeer(link, offered));
  offered.onGatheringStateChange((state) => {
    if (state === "complete" && offered === link.peer) link.tunnel.send({ op: "rtc", sdp: offered.localDescription().sdp }, undefined, { stream: CONTROL });
  });
}

function watchChannel(link, offered, channel) {
  channel.onMessage((frame) => typeof frame !== "string" && link.tunnel.directFrame(new Uint8Array(frame)));
  channel.onClosed(() => dropPeer(link, offered));
  channel.onOpen(() => useChannel(link, offered, channel));
}

function useChannel(link, offered, channel) {
  if (offered !== link.peer) return;
  link.retry = FIRST_RETRY;
  link.tunnel.useDirect({
    send: (frame) => trySend(channel, frame),
    bufferedAmount: () => (channel.isOpen() ? channel.bufferedAmount() : 0),
    close: () => dropPeer(link, offered),
  });
}

function takeAnswer(link, sdp) {
  try {
    link.peer?.setRemoteDescription(sdp, "answer");
  } catch {
    dropPeer(link, link.peer);
  }
}

function endLink(link) {
  link.ended = true;
  clearTimeout(link.timer);
  link.peer?.close();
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
