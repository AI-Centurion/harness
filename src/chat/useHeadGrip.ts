import { type PointerEvent, type RefObject, useRef } from "react";
import { MIN_HEIGHT } from "./useChatHeight";

// How far the pointer moves on the header before a press is a drag and not a click.
const DRAG_PX = 4;

// The header under the queue as the chat's toggle and its grip: a press that moves less than DRAG_PX toggles the chat
// on its click; one that moves further resizes it, opening it when dragged up while folded, and does not toggle.
export function useHeadGrip(box: RefObject<HTMLElement | null>, fold: { open: boolean; toggle: () => void }, setHeight: (h: number) => void, save: () => void) {
  const drag = useRef<{ y: number; from: number; moving: boolean } | null>(null);
  const dragged = useRef(false);
  const clamp = (h: number) => Math.min(Math.max(h, MIN_HEIGHT), innerHeight - MIN_HEIGHT);
  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || (e.target as Element).closest(".chat-new, .follow-me")) return;
    dragged.current = false;
    drag.current = { y: e.clientY, from: box.current!.offsetHeight, moving: false };
    // Captured from the press, as the first move off a folded header's few pixels would otherwise go elsewhere.
    e.currentTarget.setPointerCapture?.(e.pointerId);
  }
  function onPointerMove(e: PointerEvent) {
    const press = drag.current;
    if (!press) return;
    const up = press.y - e.clientY;
    if (!press.moving && Math.abs(up) < DRAG_PX) return;
    if (!press.moving) {
      press.moving = true;
      document.body.classList.add("resizing");
    }
    if (!fold.open && up > 0) fold.toggle();
    if (fold.open || up > 0) setHeight(clamp(press.from + up));
  }
  function onPointerUp() {
    if (drag.current?.moving) {
      document.body.classList.remove("resizing");
      dragged.current = true;
      save();
    }
    drag.current = null;
  }
  function onClick() {
    if (dragged.current) dragged.current = false;
    else fold.toggle();
  }
  return { onPointerDown, onPointerMove, onPointerUp, onPointerCancel: onPointerUp, onClick };
}
