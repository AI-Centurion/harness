import { isMac } from "./Sidebar";

// The keys that open the New item (talk false) or New chat (talk true) dialog, as App.tsx binds them.
export function newShortcut(talk: boolean) {
  if (isMac) return talk ? "⌘⇧N" : "⌘N";
  return talk ? "Ctrl+Shift+N" : "Ctrl+N";
}
