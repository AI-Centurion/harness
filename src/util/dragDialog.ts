import { phoneLayout } from "./layout";

// How much of a dragged dialog stays inside the window, in pixels, so its heading can always be grabbed again.
const DIALOG_KEEP = 48;

// A press on an open dialog's heading (its `h2`, or what is marked
// `data-drags-dialog`), or on its top edge above it, moves the dialog with the pointer, by
// its `translate`, until let go; closing it puts it back in the middle. Not the full-window image (`dialog.zoom`), the
// full-screen "Can't connect" pages (`.offline`), or the phone layout, where a dialog is about as wide as the screen.
export function dragDialog(e: PointerEvent) {
  const t = e.target;
  if (e.button !== 0 || phoneLayout.matches || !(t instanceof Element)) return;
  const d = t.closest("dialog");
  if (!d?.open || d.matches(".zoom, .offline")) return;
  const box = d.getBoundingClientRect();
  const onHeading = !!t.closest("dialog > h2, [data-drags-dialog]") && !t.closest("button, a, input, select, textarea");
  if (!onHeading && !(t === d && e.clientY - box.top < parseFloat(getComputedStyle(d).paddingTop))) return;
  e.preventDefault();
  const [x0, y0] = (d.style.translate || "0px 0px").split(" ").map((v) => parseFloat(v) || 0);
  const startX = e.clientX;
  const startY = e.clientY;
  const move = (m: PointerEvent) => {
    // Kept where at least DIALOG_KEEP pixels of it, and its top edge, stay in the window.
    const dx = Math.min(Math.max(m.clientX - startX, DIALOG_KEEP - box.right), innerWidth - DIALOG_KEEP - box.left);
    const dy = Math.min(Math.max(m.clientY - startY, -box.top), innerHeight - DIALOG_KEEP - box.top);
    d.style.translate = `${x0 + dx}px ${y0 + dy}px`;
  };
  const stop = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", stop);
    removeEventListener("pointercancel", stop);
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", stop);
  addEventListener("pointercancel", stop);
  d.addEventListener("close", () => (d.style.translate = ""), { once: true });
}
