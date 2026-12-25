import { useEffect, useRef, type KeyboardEvent, type PointerEvent } from "react";
import { isFollowing } from "../follow/session";

// Keys that scroll a focused log.
const SCROLL_KEYS = new Set(["PageUp", "PageDown", "Home", "End", "ArrowUp", "ArrowDown", " "]);
// How long after the user's last wheel, touch or key a scroll still counts as theirs; a key's smooth scroll and a
// trackpad's glide end within it.
const USER_SCROLL_MS = 500;

// Tells the user's scrolls of the log from the page's own. The user scrolls it with a wheel or trackpad, a finger,
// a scrolling key, or by dragging its scrollbar; the page scrolls it as its content or the message box changes height.
// `handlers` go on the log; `byUser` says whether a scroll happening now is the user's.
export function useUserScroll() {
  const lastInput = useRef(-Infinity);
  const dragging = useRef(false);
  useEffect(() => {
    const release = () => void (dragging.current = false);
    addEventListener("pointerup", release);
    addEventListener("pointercancel", release);
    return () => {
      removeEventListener("pointerup", release);
      removeEventListener("pointercancel", release);
    };
  }, []);
  const input = () => void (lastInput.current = Date.now());
  return {
    // Following, the presenter does.
      byUser: () => isFollowing() || dragging.current || Date.now() - lastInput.current < USER_SCROLL_MS,
    handlers: {
      onWheel: input,
      onTouchMove: input,
      onKeyDown: (e: KeyboardEvent<HTMLElement>) => SCROLL_KEYS.has(e.key) && input(),
      // On the log itself, not one of its rows: its scrollbar, held until the button is let go.
      onPointerDown: (e: PointerEvent<HTMLElement>) => {
        if (e.target === e.currentTarget) dragging.current = true;
      },
    },
  };
}
