// `harness-command item tick|open-boxes` on this runner (item-command.js): the Mac holds the brief, and lists or ticks
// the boxes of this run's own item only (src-tauri remote/runner/item.rs), so each request goes to it over the
// tunnel, and its answer comes back to the command.
import { macRequests } from "./mac-requests.js";

export const ITEM_REQUESTS = "item-requests";
export const TICK = "item tick";
export const OPEN_BOXES = "item open-boxes";
export const ANSWERED = "item answered";
const TOO_OLD = "The Harness app on the Mac is too old to list or tick a brief's boxes from a GitHub runner, so nothing changed. Say in your report which boxes are done, for the user to tick.";
const DROPPED = "The connection to the Mac dropped before it answered. A box you ticked may or may not be ticked: run `harness-command item open-boxes <number>` to see, and tick it again if it is still open.";

// The header that asks the Mac for `request`, as item-command.js `parse` gives it.
function header({ verb, number, text }) {
  return verb === "tick" ? { op: TICK, item: number, box: text } : { op: OPEN_BOXES, item: number };
}

// `folder` is the run's own, which Claude's sandbox may write to.
export function itemRequests(folder) {
  return macRequests(folder, ITEM_REQUESTS, { header, tooOld: TOO_OLD, dropped: DROPPED });
}
