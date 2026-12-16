import { useEffect, useRef, useState, type MouseEvent, type PointerEvent } from "react";
import { type QueueCall, type QueueItem } from "../util";
import { type QueueDrag } from "./rowClasses";
import { dragMove, type DragRefs, dropItem, pressedRow } from "./queueDrag";

// Dragging rows of the queue with the mouse. Pointer events, not HTML drag and drop: Tauri's window takes drag events
// for dropped files. Returns the drag under way and the handlers for the pane.
export function useQueueDrag(items: QueueItem[], call: QueueCall) {
  const [drag, setDrag] = useState<QueueDrag | null>(null);
  const refs: DragRefs = {
    start: useRef(null),
    edge: useRef({ el: null!, x: 0, y: 0, frame: 0 }),
    setDrag,
  };
  const dragged = useRef(false);
  useEffect(() => () => cancelAnimationFrame(refs.edge.current.frame), []);
  const endDrag = () => {
    cancelAnimationFrame(refs.edge.current.frame);
    refs.edge.current.frame = 0;
    refs.start.current = null;
    setDrag(null);
  };
  const onPointerUp = () => {
    dragged.current = !!drag;
    setTimeout(() => (dragged.current = false));
    if (drag) dropItem(drag, items, call);
    endDrag();
  };
  return {
    drag,
    handlers: {
      onPointerDown: (e: PointerEvent) => void (refs.start.current = pressedRow(e) ?? refs.start.current),
      onPointerMove: (e: PointerEvent<HTMLElement>) => dragMove(e, refs, drag, endDrag),
      onPointerUp,
      onPointerCancel: endDrag,
      // The click that ends a drag does not open the item.
      onClickCapture: (e: MouseEvent) => void (dragged.current && e.stopPropagation()),
    },
  };
}
