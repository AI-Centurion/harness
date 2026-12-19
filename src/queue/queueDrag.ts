import { type PointerEvent } from "react";
import { type QueueCall, type QueueItem } from "../util";
import { type QueueDrag } from "./rowClasses";

// A row of Todo under the pointer puts the item before it, or, in the middle half of a row another ticket may be nested
// under, nests it there; the rest of a section, at its bottom.
function dropAt(x: number, y: number, id: number): QueueDrag {
  const el = document.elementFromPoint(x, y);
  const li = el?.closest<HTMLElement>("li.queue-item[data-to]");
  if (li) {
    const at = Number(li.dataset.id);
    if (li.dataset.lead && at !== id && inMiddle(li.getBoundingClientRect(), y)) return { id, before: null, to: li.dataset.to!, nest: at };
    return { id, before: at, to: li.dataset.to! };
  }
  const sec = el?.closest<HTMLElement>(".queue-section[data-to]");
  return { id, before: null, to: sec ? sec.dataset.to! : "" };
}

// Whether `y` is in the middle half of box `r`.
const inMiddle = (r: DOMRect, y: number) => y > r.top + r.height / 4 && y < r.bottom - r.height / 4;

// How far to scroll a pane with box `r` in one frame for a pointer at `y`: down near its bottom edge, up near its top,
// faster the nearer.
function edgeScrollStep(r: DOMRect, y: number) {
  const close = (d: number) => Math.min(40, Math.max(0, 40 - d)); // 0 at 40 px from the edge, 40 at it or past it
  return ((close(r.bottom - y) - close(y - r.top)) / 40) * 15;
}

// The press a drag starts from, and the pointer and frame that scroll the pane while it is near the top or bottom edge.
export type DragRefs = {
  start: { current: { id: number; x: number; y: number } | null };
  edge: { current: { el: HTMLElement; x: number; y: number; frame: number } };
  setDrag: (drag: QueueDrag | null) => void;
};

// Pointer capture stops the browser scrolling the pane, so scroll it here, one step a frame.
function scrollEdge(refs: DragRefs) {
  const e = refs.edge.current;
  const start = refs.start.current;
  const r = e.el.getBoundingClientRect();
  const step = edgeScrollStep(r, e.y);
  if (!start || !step) return (e.frame = 0);
  const before = e.el.scrollTop;
  e.el.scrollTop += step;
  if (e.el.scrollTop === before) return (e.frame = 0);
  refs.setDrag(dropAt(e.x, Math.min(Math.max(e.y, r.top + 1), r.bottom - 1), start.id));
  e.frame = requestAnimationFrame(() => scrollEdge(refs));
}

// A left mouse press on a movable row, outside its menus and links, may start a drag.
export function pressedRow(e: PointerEvent) {
  const target = e.target as Element;
  const li = target.closest<HTMLElement>("li.queue-item[data-movable]");
  if (e.button !== 0 || e.pointerType !== "mouse" || !li || target.closest("select, input, a")) return null;
  return { id: Number(li.dataset.id), x: e.clientX, y: e.clientY };
}

// The drag starts once the pointer has gone 5 px from the press.
const pastSlop = (e: PointerEvent, start: { x: number; y: number }) => Math.abs(e.clientX - start.x) >= 5 || Math.abs(e.clientY - start.y) >= 5;

// What a drop does. Dropping on the middle of a row nests the item under it. A failed item has no brief to start:
// dropping it on In progress does nothing. Dropping into Overnight marks the item overnight; dropping it from there into
// Todo unmarks it. A nested item dropped anywhere else leaves its bundle first.
export async function dropItem(drag: QueueDrag, items: QueueItem[], call: QueueCall) {
  const item = items.find((i) => i.id === drag.id);
  if (drag.nest !== undefined) return void call("nest_item", { id: drag.id, lead: drag.nest });
  if (!drag.to || drag.before === drag.id || (drag.to === "working" && item?.state === "failed")) return;
  if (item?.lead_id != null && !(await call("unnest_item", { id: drag.id }))) return;
  if (drag.to === "working") call("start_queue_item", { id: drag.id });
  else placeItem(drag, !!item?.overnight, call);
}

// A drop into Todo or Overnight: marks or unmarks the item overnight as it changes section, then moves it. The move
// waits for the mark, since a second command on an item that has one running does nothing; it is not made if the
// mark failed.
async function placeItem(drag: QueueDrag, wasOvernight: boolean, call: QueueCall) {
  const overnight = drag.to === "overnight";
  if (overnight !== wasOvernight && !(await call("set_queue_item_overnight", { id: drag.id, on: overnight }))) return;
  call("move_queue_item", { id: drag.id, before: drag.before });
}

// A pointer move: starts the drag once past the slop, then follows the pointer with the drop and the edge scrolling.
export function dragMove(e: PointerEvent<HTMLElement>, refs: DragRefs, drag: QueueDrag | null, endDrag: () => void) {
  const start = refs.start.current;
  if (start && !(e.buttons & 1)) return endDrag(); // released outside the queue before the drag began
  if (!start || (!drag && !pastSlop(e, start))) return;
  if (!drag) e.currentTarget.setPointerCapture(e.pointerId);
  refs.setDrag(dropAt(e.clientX, e.clientY, start.id));
  Object.assign(refs.edge.current, { el: e.currentTarget, x: e.clientX, y: e.clientY });
  if (!refs.edge.current.frame) refs.edge.current.frame = requestAnimationFrame(() => scrollEdge(refs));
}
