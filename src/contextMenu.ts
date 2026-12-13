// The web view's own right-click menu (Reload, AutoFill, …) does not belong in the app. It stays where it helps:
// in text fields, which need cut, copy and paste, and over selected text, which needs Copy.
const EDITABLE = "input, textarea, [contenteditable]:not([contenteditable=false])";

export function allowNativeMenu(target: EventTarget | null, selection: Selection | null): boolean {
  const node = target as Node | null;
  const element = node && node.nodeType === Node.TEXT_NODE ? node.parentElement : (node as Element | null);
  if (element?.closest?.(EDITABLE)) return true;
  return !!selection && !selection.isCollapsed && selection.toString() !== "";
}

// Stops the web view's default menu on `doc`; returns the function that removes the listener. It runs after the
// handlers of elements with their own menu, which have already opened it or prevented the default.
export function blockDefaultContextMenu(doc: Document = document): () => void {
  const onContextMenu = (e: MouseEvent) => {
    if (!allowNativeMenu(e.target, doc.getSelection())) e.preventDefault();
  };
  doc.addEventListener("contextmenu", onContextMenu);
  return () => doc.removeEventListener("contextmenu", onContextMenu);
}
