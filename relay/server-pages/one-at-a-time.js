// Every server a phone opens shares one address, and so what a browser saves for it. Opening a server closes the page of
// another one and clears what it saved. The Mac refuses the closed one's requests too (phone_servers/grants.rs).
const CLOSED = "/__harness/closed";
// This address's own database (loader/store.js).
const OWN = "harness";

const channel = new BroadcastChannel("harness-open-server");

// Tells the other pages that `server` is open here, and closes this one when another says so of another server.
export function closeOtherServers(server) {
  channel.onmessage = ({ data }) => data.opened && data.opened !== server && location.replace(CLOSED);
  channel.postMessage({ opened: server });
}

export async function clearSaved() {
  localStorage.clear();
  sessionStorage.clear();
  for (const name of await caches.keys()) await caches.delete(name);
  for (const { name } of await indexedDB.databases()) if (name !== OWN) indexedDB.deleteDatabase(name);
}
