// The page a phone or an invited person opens: /m/<room>/ on the relay. It makes this browser's key, opens the Noise
// tunnel to the Mac, and then starts the app, whose files come from the Mac through the tunnel (bridge.js). The app's
// src/transport.ts reaches the Mac through `window.__harness`.
import { deviceName, link as linkIn, pasted, room as roomIn } from "./address.js";
import { serveFiles, getFile, startApp, workerInControl } from "./bridge.js";
import { Link } from "./link.js";
import { goDirect } from "./rtc.js";
import { newKeyPair } from "./noise.js";
import { askLink, askName, show } from "./screen.js";
import { load, save } from "./store.js";

const room = roomIn(location.pathname);

// This browser's record for the room, made or updated from a pairing or invite link in the address.
async function record(from) {
  const saved = await load(room);
  if (!from) return saved;
  // Out of the address bar, history and bookmarks: the code works once.
  history.replaceState(null, "", location.pathname + location.search);
  // Pairing again shows the app's welcome steps again (WELCOME_KEY in src/transport.ts).
  if (from.kind === "pair") localStorage.removeItem("phoneWelcomeDone");
  const name = from.kind === "invite" ? await askName(saved?.name) : (saved?.name ?? deviceName(navigator.userAgent));
  const next = { device: saved?.device ?? (await newKeyPair()), mac: from.mac, name };
  await save(room, next);
  return next;
}

async function main() {
  if (!room) return show("This is not a Harness page.", "Open the link from Harness on your Mac.");
  let from = linkIn(location.hash);
  let r = await record(from);
  // A browser with no key here, such as an iPhone's Home Screen app, which keeps its storage apart from Safari's.
  while (!r) {
    const found = await askLink((text) => pasted(text, room, location.origin));
    if (found.go) return location.assign(found.go);
    from = found.link;
    r = await record(from);
  }
  const hello = (first) => ({ name: r.name, ...(first && from ? { [from.kind]: from.code } : {}) });
  const socket = (signal) => {
    const ws = new WebSocket(`${location.origin.replace(/^http/, "ws")}/r/${room}/device`);
    signal?.addEventListener("abort", () => ws.close());
    return ws;
  };
  // A tunnel that moves off the relay onto a data channel straight to the Mac once one opens.
  const tunnel = async (first, signal) => {
    const opened = await Link.open(socket(signal), r.device, r.mac, hello(first));
    goDirect(opened.link);
    return opened;
  };
  // A new tunnel, after the last one closed. The app aborts `signal` when it gives up on it.
  const connect = async (signal) => (await tunnel(false, signal)).link;
  let opened;
  try {
    opened = await tunnel(true);
  } catch (e) {
    show(e.asking ? "Waiting for the owner" : "Can't connect to Harness", e.message);
    return setTimeout(() => location.reload(), e.asking ? 10_000 : 5_000);
  }
  const harness = { link: opened.link, access: opened.access, room, connect };
  window.__harness = harness;
  serveFiles(() => harness.link);
  await workerInControl();
  const page = await getFile(harness.link, "/index.html");
  if (page.status !== 200) return show("Can't open Harness", new TextDecoder().decode(page.body));
  startApp(new TextDecoder().decode(page.body));
}

main().catch((e) => show("Can't open Harness", String(e?.message ?? e)));
