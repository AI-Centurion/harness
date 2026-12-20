// What this browser keeps for each Mac (room), in IndexedDB: its own key pair, made here and never exportable, the
// Mac's Noise public key from the pairing or invite link, and the name it gives the Mac.

const open = () =>
  new Promise((resolve, reject) => {
    const req = indexedDB.open("harness", 1);
    req.onupgradeneeded = () => req.result.createObjectStore("rooms");
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });

async function run(mode, use) {
  const db = await open();
  return new Promise((resolve, reject) => {
    const req = use(db.transaction("rooms", mode).objectStore("rooms"));
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  }).finally(() => db.close());
}

// `{ device, mac, name }` for `room`, or undefined before this browser was paired or invited there.
export const load = (room) => run("readonly", (s) => s.get(room));
export const save = (room, record) => run("readwrite", (s) => s.put(record, room));
