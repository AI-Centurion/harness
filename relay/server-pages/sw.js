// The service worker of the address a phone opens servers at. It gives each request of a server's page to the page
// around it (open.js), which has the tunnel to the Mac (requests.js), and streams the answer back. Nothing is cached.

const OURS = "/__harness/";
const OPEN = "/__harness/open";
const NO_BODY = [204, 205, 304];
// How much of an answer waits here for the browser to take it.
const WAITING = 256 * 1024;

// The page that shows the server now, by its client id. Kept in a cache too, as the browser stops an idle worker.
let showing = null;
const KEPT = "harness-showing";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

self.addEventListener("message", (e) => {
  if (!e.data?.showing || new URL(e.source.url).pathname !== OPEN) return;
  showing = e.source.id;
  const kept = caches.open(KEPT).then((cache) => cache.put(OPEN, new Response(showing)));
  e.waitUntil(kept.finally(() => e.ports[0]?.postMessage(true)));
});

self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (url.origin !== location.origin || url.pathname.startsWith(OURS)) return;
  const path = url.pathname + url.search;
  // A page of the server in a tab of its own needs the page around it. The path stays after the #, which is not sent.
  if (e.request.mode === "navigate" && e.request.destination === "document") {
    return e.respondWith(Response.redirect(`${OPEN}#path=${encodeURIComponent(path + url.hash)}`));
  }
  const answer = fromServer(e.request, path);
  // Keeps this worker running until the whole body has gone.
  e.waitUntil(answer.then(({ sent }) => sent));
  e.respondWith(answer.then(({ response }) => response));
});

async function pageAround() {
  const id = showing ?? (await (await caches.match(OPEN, { cacheName: KEPT }))?.text());
  const page = id && (await self.clients.get(id));
  if (page) return page;
  return (await self.clients.matchAll({ type: "window", includeUncontrolled: true })).find((c) => new URL(c.url).pathname === OPEN);
}

async function fromServer(request, path) {
  const page = await pageAround();
  if (!page) return { response: failed("Open the server again from Harness on this phone.") };
  const body = ["GET", "HEAD"].includes(request.method) ? null : await request.arrayBuffer();
  const headers = [...request.headers];
  if (request.referrer) headers.push(["referer", request.referrer]);
  const { port1, port2 } = new MessageChannel();
  const asked = { method: request.method, path, headers, body, navigates: request.mode === "navigate", sendsCookies: request.credentials !== "omit" };
  const answer = answered(port1);
  page.postMessage({ request: asked }, body ? [port2, body] : [port2]);
  return answer;
}

// The answer that comes on `port`: the response once its head arrived, and a promise of its body's end.
function answered(port) {
  let end;
  const sent = new Promise((resolve) => (end = resolve));
  let untold = 0;
  let controller;
  const tell = () => {
    if (untold) port.postMessage({ taken: untold });
    untold = 0;
  };
  const cancel = () => (port.postMessage({ cancel: true }), end());
  const body = new ReadableStream({ start: (c) => (controller = c), pull: tell, cancel }, new ByteLengthQueuingStrategy({ highWaterMark: WAITING }));
  return new Promise((resolve) => {
    let begun = false;
    port.onmessage = ({ data }) => {
      if (data.status) {
        begun = true;
        const { status, headers } = data;
        return resolve({ response: new Response(NO_BODY.includes(status) ? null : body, { status, headers }), sent });
      }
      if (data.bytes) return (untold += data.bytes.length), controller.enqueue(data.bytes);
      if (data.end) controller.close();
      else if (begun) controller.error(new Error(data.error));
      else resolve({ response: failed(data.error) });
      end();
    };
  });
}

const failed = (why) => new Response(why, { status: 502, headers: { "Content-Type": "text/plain; charset=utf-8" } });
