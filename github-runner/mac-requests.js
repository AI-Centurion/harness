// Requests a `harness-command` call on this runner leaves for the Mac (requests.js), each sent over the tunnel with an
// id and answered by the Mac with the same id (automerge.js, item.js).
import { randomUUID } from "node:crypto";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { takeRequests } from "./requests.js";

// `folder` is the run's own, which Claude's sandbox may write to, and `name` the folder in it for these requests.
// `header(request)` is what goes to the Mac for a request, `tooOld` the error when the Mac's Harness does not take
// them, and `dropped` the error when the connection closes before the Mac answers.
export function macRequests(folder, name, { header, tooOld, dropped }) {
  const requests = join(folder, name);
  mkdirSync(requests, { recursive: true });
  const waiting = new Map();
  return {
    // Sends each request that has arrived since to the Mac with `send(header)`; `macKnows` says whether its Harness
    // takes these requests.
    takeRequests: (send, macKnows) => takeRequests(requests, (request) => {
      if (!macKnows) throw new Error(tooOld);
      return sendToMac(waiting, send, header(request));
    }),
    // The Mac's answer to a request.
    answered: (answer) => {
      const asked = waiting.get(answer.id);
      waiting.delete(answer.id);
      if (answer.failed !== undefined) asked?.reject(new Error(answer.failed));
      else asked?.resolve(answer.said);
    },
    // The connection closed: no answer comes to the requests sent on it.
    dropped: () => {
      for (const asked of waiting.values()) asked.reject(new Error(dropped));
      waiting.clear();
    },
  };
}

// Sends `asked` to the Mac with a new id, and waits in `waiting` for the answer with that id.
function sendToMac(waiting, send, asked) {
  return new Promise((resolve, reject) => {
    const id = randomUUID();
    waiting.set(id, { resolve, reject });
    send({ ...asked, id });
  });
}
