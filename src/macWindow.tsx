import { isRemote } from "./transport";

// Whether the page is in the Mac app's window, whose close, minimize and zoom buttons lie over the page's top left. The
// mock UI (mock.html) counts as the Mac app, except with a phone's user agent, as the phone screenshots have.
export const isMacWindow = !isRemote && navigator.userAgent.includes("Macintosh");

const DRAG_REGION = "data-tauri-drag-region";
// As high as .window-drag-strip.
const DRAG_STRIP_HEIGHT = 12;

// Moves the window when dragged: along the top of a view that has no row of its own there.
export const WindowDragStrip = () => <div className="window-drag-strip" data-tauri-drag-region />;

// An open dialog takes every press in the window, so the empty area at the window's top is then the dialog's own.
// Marked on pointerdown, before the mousedown on which Tauri looks for the mark. Added before dragDialog, which would
// take the press to move the dialog.
export function dragWindowByDialogTop(e: PointerEvent) {
  if (!(e.target instanceof HTMLDialogElement)) return;
  if (e.target.toggleAttribute(DRAG_REGION, e.clientY < DRAG_STRIP_HEIGHT)) e.stopImmediatePropagation();
}
