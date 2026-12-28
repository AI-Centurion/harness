import { type CSSProperties, useEffect, useId, useRef, useState } from "react";

const WIDTH = 300;
const GAP = 6;

// Under the button, or over it in the lower half of the window, and never past the window's sides.
function placeBy(button: HTMLElement): CSSProperties {
  const at = button.getBoundingClientRect();
  const left = Math.max(GAP, Math.min(at.left, innerWidth - WIDTH - GAP));
  return at.bottom < innerHeight / 2 ? { left, top: at.bottom + GAP } : { left, bottom: innerHeight - at.top + GAP };
}

// A bubble a button opens, in the top layer so no panel clips it, placed by the button. A click elsewhere, Escape or a
// scroll of what is behind it closes it. Spread `bubbleProps` on the bubble and give `bubbleId` to the button's popoverTarget.
export function useBubble() {
  const bubbleId = useId();
  const button = useRef<HTMLButtonElement>(null);
  const bubble = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<CSSProperties>({});
  useEffect(() => {
    if (!open) return;
    // The bubble is mounted while it is open.
    const close = (e: Event) => !bubble.current!.contains(e.target as Node) && bubble.current!.hidePopover();
    document.addEventListener("scroll", close, true);
    return () => document.removeEventListener("scroll", close, true);
  }, [open]);
  const bubbleProps = {
    ref: bubble,
    id: bubbleId,
    popover: "auto" as const,
    className: "help-bubble",
    style: { width: WIDTH, ...place },
    // The button is mounted with the bubble.
    onBeforeToggle: (e: { newState: string }) => e.newState === "open" && setPlace(placeBy(button.current!)),
    onToggle: (e: { newState: string }) => setOpen(e.newState === "open"),
  };
  return { bubbleId, button, bubble, open, bubbleProps };
}
