// The service worker of the page on the relay (relay/loader). The app's own files are not on the relay: each request
// for one goes to the page that asked, which fetches it from the Mac through its tunnel (relay/loader/bridge.js).
// Nothing is cached. It also shows the notifications the Mac sends (at the end).

// What the relay serves itself; every other path on this origin is a file of the app.
const RELAY = /^\/(m|r|loader)\/|^\/(sw\.js|[\w-]+\.png)$/;

// A new version takes over open pages at once, so a fix reaches phones without closing the app.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (url.origin !== location.origin || e.request.mode === "navigate" || e.request.method !== "GET" || RELAY.test(url.pathname)) return;
  e.respondWith(fromPage(e.clientId, url.pathname + url.search));
});

// Asks the page (or, for a request from a worker, any page) for the file at `path`.
async function fromPage(clientId, path) {
  const asker = clientId && (await self.clients.get(clientId));
  const page = asker?.type === "window" ? asker : (await self.clients.matchAll({ type: "window" }))[0];
  if (!page) return new Response("No Harness page is open.", { status: 503 });
  const { port1, port2 } = new MessageChannel();
  const answer = new Promise((resolve) => (port1.onmessage = (e) => resolve(e.data)));
  page.postMessage({ fetch: path }, [port2]);
  const { status, type, body } = await answer;
  return new Response(body, { status, headers: { "Content-Type": type, "Cache-Control": "no-store" } });
}

// A notification from Harness on the Mac (src-tauri/src/push.rs): one line as body, shown alone as the notification's
// title, the Mac's room, and what a tap opens: { project } for that project's page, plus { pr, repo } for a pull
// request in it or { item } for the queue worker that asked. Without `badge` Android shows Chrome's logo in the status
// bar.
self.addEventListener("push", (e) => {
  let m = {};
  try {
    m = e.data.json();
  } catch {}
  const open = m.open && typeof m.open === "object" ? new URLSearchParams(m.open).toString() : "";
  const room = typeof m.room === "string" && /^[\w-]{43}$/.test(m.room) ? m.room : "";
  e.waitUntil(self.registration.showNotification(m.body || "Harness", { icon: "/icon-192.png", badge: "/badge-96.png", data: { open, room } }));
});

// A tap on it brings that Mac's open Harness page forward, or opens one; either way the page is told what to open
// (src/app/useNotificationTargets.ts checks it against what it has loaded).
self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  const { open = "", room = "" } = e.notification.data ?? {};
  const page = room ? `/m/${room}/` : "/";
  e.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((all) => {
      const mine = all.find((c) => new URL(c.url).pathname === page);
      if (!mine) return self.clients.openWindow(open ? `${page}#${open}` : page);
      if (open) mine.postMessage({ open });
      return mine.focus();
    }),
  );
});
