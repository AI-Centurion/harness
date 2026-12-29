// `harness-command automerge stop "<why>"` on this runner (automerge-command.js): the Mac stops automerge for this
// run's own item (src-tauri remote/runner/automerge.rs), so each request goes to it over the tunnel, and its answer
// comes back to the command. The request names no item: the Mac knows the run's.
import { randomUUID } from "node:crypto";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { takeRequests } from "./requests.js";

export const AUTOMERGE_REQUESTS = "automerge-requests";
export const STOP = "automerge stop";
export const STOPPED = "automerge stopped";
const TOO_OLD = "The Harness app on the Mac is too old to stop automerge from a GitHub runner, so nothing changed. Say in your report that the user has to turn automerge off for this item.";
const DROPPED = "The connection to the Mac dropped before it answered, so automerge may or may not be stopped. Run the command again: on an item already stopped it changes nothing.";

// `folder` is the run's own, which Claude's sandbox may write to.
export function automergeRequests(folder) {
  const requests = join(folder, AUTOMERGE_REQUESTS);
  mkdirSync(requests, { recursive: true });
  const waiting = new Map();
  return {
    // Sends each request that has arrived since to the Mac with `send(header)`; `macKnows` says whether its Harness
    // takes the request.
    takeRequests: (send, macKnows) => takeRequests(requests, (request) => sendToMac(waiting, send, macKnows, request)),
    // The Mac's answer to a request.
    answered: (header) => {
      const asked = waiting.get(header.id);
      waiting.delete(header.id);
      if (header.failed !== undefined) asked?.reject(new Error(header.failed));
      else asked?.resolve(header.said);
    },
    // The connection closed: no answer comes to the requests sent on it.
    dropped: () => {
      for (const asked of waiting.values()) asked.reject(new Error(DROPPED));
      waiting.clear();
    },
  };
}

function sendToMac(waiting, send, macKnows, { reason }) {
  if (!macKnows) throw new Error(TOO_OLD);
  return new Promise((resolve, reject) => {
    const id = randomUUID();
    waiting.set(id, { resolve, reject });
    send({ op: STOP, id, reason });
  });
}
