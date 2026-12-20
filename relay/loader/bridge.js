// The page's half of the service worker (public/sw.js): the worker passes each request for the app's own files to the
// page, which fetches it from the Mac through the tunnel. Nothing is cached anywhere.

// Answers the worker's `{ fetch: path }` messages with `{ status, type, body }`, through `link()`.
export function serveFiles(link) {
  navigator.serviceWorker.addEventListener("message", async (e) => {
    const path = e.data?.fetch;
    if (typeof path !== "string" || !e.ports[0]) return;
    e.ports[0].postMessage(await getFile(link(), path));
  });
}

export async function getFile(link, path) {
  try {
    const { header, body } = await link.request({ op: "get", path });
    return { status: header.status ?? 502, type: header.type ?? "application/octet-stream", body };
  } catch {
    return { status: 502, type: "text/plain", body: new TextEncoder().encode("The Mac could not be reached.") };
  }
}

// Resolves once the worker controls this page, so the app's scripts load through it.
export async function workerInControl() {
  const sw = navigator.serviceWorker;
  await sw.register("/sw.js");
  if (sw.controller) return;
  await new Promise((resolve) => sw.addEventListener("controllerchange", resolve, { once: true }));
}

// Puts the app's index.html, fetched from the Mac, in place of the loader's page, and starts its scripts.
export function startApp(html) {
  const doc = new DOMParser().parseFromString(html, "text/html");
  const scripts = [];
  const take = (el) => (el.tagName === "SCRIPT" ? scripts.push(el) : el.matches('link[rel="manifest"]') ? null : el);
  // The loader's manifest stays: it names this Mac's page, where the app's names none.
  const manifest = document.querySelector('link[rel="manifest"]');
  document.head.replaceChildren(...[manifest, ...[...doc.head.children].map(take)].filter(Boolean));
  document.body.replaceChildren(...[...doc.body.children].map(take).filter(Boolean));
  for (const old of scripts) {
    const s = document.createElement("script");
    for (const a of old.attributes) s.setAttribute(a.name, a.value);
    s.textContent = old.textContent;
    document.body.append(s);
  }
}
