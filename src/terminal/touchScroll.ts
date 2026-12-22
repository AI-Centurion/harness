import type { Terminal } from "@xterm/xterm";

/**
 * xterm has no touch scrolling, so a one-finger vertical drag becomes a line-sized wheel event per row dragged,
 * which xterm handles as it does the Mac's wheel: a mouse report if the app asked for them, else Up/Down on the
 * alternate screen.
 */
export function scrollByTouch(el: HTMLElement, term: Terminal, signal: AbortSignal) {
  let touchY = 0;
  el.addEventListener("touchstart", (e) => (touchY = e.touches[0].clientY), { passive: true, signal });
  el.addEventListener(
    "touchmove",
    (e) => {
      if (e.touches.length !== 1) return;
      e.preventDefault(); // no page scroll or bounce behind the terminal
      const { clientX, clientY } = e.touches[0];
      const rowHeight = el.clientHeight / term.rows;
      while (Math.abs(clientY - touchY) >= rowHeight) {
        const scrollsBack = clientY > touchY; // finger moving down shows earlier lines, as with natural scrolling
        touchY += scrollsBack ? rowHeight : -rowHeight;
        term.element?.dispatchEvent(new WheelEvent("wheel", { deltaY: scrollsBack ? -1 : 1, deltaMode: WheelEvent.DOM_DELTA_LINE, clientX, clientY }));
      }
    },
    { passive: false, signal },
  );
}
