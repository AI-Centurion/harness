// Ref callback that focuses its element the next time it mounts after arm(),
// so focus lands somewhere sensible when an inline field or menu closes.
// A drag handle on the edge between two panes; side says which side of the handle the resized pane is on.
// The pane's width is the pointer's distance from the window edge on that side; for `bottom`, its height is the
// pointer's distance from the window's bottom edge. done runs when a drag or key press ends.
export function ResizeHandle({ label, side, value, min, max, floor, set, done }: {
  label: string;
  side: "left" | "right" | "bottom";
  value: number;
  min: number;
  max: number;
  floor?: number; // a width the pointer holds above; an arrow key stepping down from it hides the pane (width 0)
  set: (width: number) => void;
  done?: () => void;
}) {
  const clamp = (w: number) => Math.min(max, Math.max(min, Math.round(w)));
  const keys: Record<string, number> = side === "bottom" ? { ArrowUp: 10, ArrowDown: -10 } : { ArrowRight: 10, ArrowLeft: -10 };
  const size = (e: { clientX: number; clientY: number }) => ({ left: e.clientX, right: innerWidth - e.clientX, bottom: innerHeight - e.clientY })[side];
  return (
    <div
      className={`resize-handle ${side}`}
      role="separator"
      aria-orientation={side === "bottom" ? "horizontal" : "vertical"}
      aria-label={label}
      aria-valuenow={value}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      onPointerDown={(e) => {
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        document.body.classList.add("resizing");
      }}
      onPointerMove={(e) =>
        e.currentTarget.hasPointerCapture(e.pointerId) && set(clamp(size(e)))
      }
      onLostPointerCapture={() => (document.body.classList.remove("resizing"), done?.())}
      onKeyDown={(e) => {
        const step = keys[e.key];
        if (!step) return;
        e.preventDefault();
        const next = value + (side === "right" ? -step : step);
        set(floor !== undefined && next < floor ? 0 : clamp(next));
        done?.();
      }}
    />
  );
}
