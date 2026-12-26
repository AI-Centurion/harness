// The page a phone opens a server at: /__harness/open#<ticket>.<the Mac's Noise key>. It opens a tunnel to the Mac that
// reaches that server only, and shows the server's page in a frame. The frame's requests come through the service
// worker (sw.js) and its WebSockets and cookies through page.js, which this page adds to each of the server's pages.
//
// Every server a phone opens shares this address, so the browser does not keep them apart. One is open at a time:
// opening another closes this page and clears what the last one saved.
import { load, save } from "../loader/store.js";
import { newKeyPair } from "../loader/noise.js";
import { show } from "../loader/screen.js";
import { fromB64url } from "../loader/address.js";
import { answerRequests, showThisPage } from "./requests.js";
import { MacConnection } from "./connection.js";
import { CookieJar } from "./cookies.js";
import { clearSaved, closeOtherServers } from "./one-at-a-time.js";
import { openSocket } from "./sockets.js";

const TICKET = /^#([\w-]+)\.([\w-]{43})$/;
const PATH = "#path=";
const AGAIN = "Open the server again from Harness on this phone.";

const frame = document.getElementById("server");

// The frame's place goes in this page's address, for a reload.
function keepPlace() {
  const { pathname, search, hash } = frame.contentWindow.location;
  if (pathname !== "blank") history.replaceState(null, "", PATH + encodeURIComponent(pathname + search + hash));
  document.title = frame.contentDocument.title || document.title;
}

async function main() {
  const { origin, room } = await (await fetch("/__harness/relay.json")).json();
  const ticket = location.hash.match(TICKET);
  const place = location.hash.startsWith(PATH) ? decodeURIComponent(location.hash.slice(PATH.length)) : null;
  // Out of the address bar and history: the ticket works once.
  if (ticket) history.replaceState(null, "", location.pathname);
  const record = (await load(room)) ?? { device: await newKeyPair() };
  if (ticket) record.mac = fromB64url(ticket[2]);
  if (!record.mac) return show("No server to open", AGAIN);

  await navigator.serviceWorker.register("/__harness/sw.js", { scope: "/" });
  const worker = await navigator.serviceWorker.ready;

  const reconnecting = document.getElementById("reconnecting");
  const mac = new MacConnection({
    address: `${origin.replace(/^http/, "ws")}/r/${room}/device`,
    record,
    onChange: (connected) => (reconnecting.hidden = connected || frame.hidden),
    onRefused: (why) => ((frame.hidden = true), frame.removeAttribute("src"), (document.getElementById("loader").hidden = false), show("Can't open the server", why)),
  });
  const answer = await mac.open(ticket?.[1] ?? "");
  closeOtherServers(answer.server);
  if (record.server !== answer.server) {
    await clearSaved();
    Object.assign(record, { server: answer.server, cookies: [] });
  }
  await save(room, record);

  const cookies = new CookieJar(record.cookies, () => save(room, { ...record, cookies: cookies.all }));
  // For page.js, in the server's pages.
  window.harnessServer = { cookies, host: answer.host, openSocket: (...asked) => openSocket(mac, cookies, ...asked) };
  answerRequests(mac, cookies);
  await showThisPage(worker);
  document.addEventListener("visibilitychange", () => document.hidden || (showThisPage(worker), mac.check()));

  document.title = answer.name;
  document.getElementById("loader").hidden = true;
  frame.hidden = false;
  frame.addEventListener("load", keepPlace);
  frame.src = place?.startsWith("/") ? place : answer.path;
}

main().catch((e) => show("Can't open the server", String(e?.message ?? e)));
