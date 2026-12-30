// `harness-command automerge stop "<why>"` on this runner (automerge-command.js): the Mac stops automerge for this
// run's own item (src-tauri remote/runner/automerge.rs), so each request goes to it over the tunnel, and its answer
// comes back to the command. The request names no item: the Mac knows the run's.
import { macRequests } from "./mac-requests.js";

export const AUTOMERGE_REQUESTS = "automerge-requests";
export const STOP = "automerge stop";
export const STOPPED = "automerge stopped";
const TOO_OLD = "The Harness app on the Mac is too old to stop automerge from a GitHub runner, so nothing changed. Say in your report that the user has to turn automerge off for this item.";
const DROPPED = "The connection to the Mac dropped before it answered, so automerge may or may not be stopped. Run the command again: on an item already stopped it changes nothing.";

// `folder` is the run's own, which Claude's sandbox may write to.
export function automergeRequests(folder) {
  return macRequests(folder, AUTOMERGE_REQUESTS, { header: ({ reason }) => ({ op: STOP, reason }), tooOld: TOO_OLD, dropped: DROPPED });
}
