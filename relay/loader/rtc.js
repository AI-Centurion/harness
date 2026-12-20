// Sets up a WebRTC data channel straight to the Mac, so the tunnel's frames stop going through the relay. The offer
// and the Mac's answer go through the tunnel itself, which already proved both sides; the frames on the channel are
// still sealed by the tunnel. The Mac's side is src-tauri/src/remote/rtc.rs. When anything fails, nothing changes and
// the tunnel stays on the relay.

const ICE_SERVERS = [{ urls: "stun:stun.cloudflare.com:3478" }];
// How long to gather this browser's candidates before offering what it has, and to wait for the channel to open.
const GATHER_MS = 3_000;
const OPEN_MS = 20_000;

// Moves `link` onto a data channel once one opens. Resolves to whether it did.
export async function goDirect(link, Peer = globalThis.RTCPeerConnection) {
  if (!Peer || link.closed) return false;
  const pc = new Peer({ iceServers: ICE_SERVERS });
  const dc = pc.createDataChannel("tunnel", { ordered: true });
  dc.binaryType = "arraybuffer";
  try {
    await pc.setLocalDescription(await pc.createOffer());
    await within(GATHER_MS, gathered(pc));
    const { header } = await link.request({ op: "rtc", sdp: pc.localDescription.sdp });
    if (header.status !== 200 || typeof header.sdp !== "string") throw new Error("The Mac did not take the offer.");
    await pc.setRemoteDescription({ type: "answer", sdp: header.sdp });
    if (!(await within(OPEN_MS, opened(dc)))) throw new Error("The data channel did not open.");
  } catch {
    pc.close();
    return false;
  }
  link.useDirect(dc, () => pc.close());
  return !!link.direct;
}

const gathered = (pc) =>
  new Promise((resolve) => {
    if (pc.iceGatheringState === "complete") return resolve(true);
    pc.addEventListener("icegatheringstatechange", () => pc.iceGatheringState === "complete" && resolve(true));
  });

const opened = (dc) =>
  new Promise((resolve) => {
    if (dc.readyState !== "connecting") return resolve(dc.readyState === "open");
    dc.addEventListener("open", () => resolve(true), { once: true });
    dc.addEventListener("close", () => resolve(false), { once: true });
  });

// What `promise` gives within `ms`, else false.
const within = (ms, promise) => Promise.race([promise, new Promise((resolve) => setTimeout(() => resolve(false), ms))]);
