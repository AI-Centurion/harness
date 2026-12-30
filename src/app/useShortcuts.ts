import { useEffect, useRef } from "react";
import { isMac } from "./Sidebar";

// What the window's shortcuts act on, as of the last render.
export type ShortcutActions = {
  setupLocked: boolean;
  guest: boolean;
  openSettings: () => void;
  openNewItem: (talk?: boolean) => void;
  openHarnessItem: () => void;
  openFind: () => void;
  openSwitcher: () => void;
  toggleChat: () => void;
  goBack: () => void;
  goForward: () => void;
};

type Shortcut = { key: string; shift: boolean; macOnly?: boolean; action: (actions: ShortcutActions) => void };

// Each shortcut is Cmd on a Mac, Ctrl elsewhere, never with Alt, and with Shift only where `shift` says. `macOnly` ones
// have no Ctrl form: Ctrl+[ is Escape in a terminal, Ctrl+Shift+C copies in one.
const SHORTCUTS: Shortcut[] = [
  { key: ",", shift: false, action: (a) => !a.setupLocked && a.openSettings() },
  { key: "n", shift: false, action: (a) => a.openNewItem() },
  { key: "n", shift: true, action: (a) => a.openNewItem(true) },
  { key: "f", shift: true, action: (a) => !a.setupLocked && !a.guest && a.openHarnessItem() },
  { key: "f", shift: false, action: (a) => a.openFind() },
  { key: "t", shift: false, action: (a) => !a.setupLocked && !a.guest && a.openSwitcher() },
  { key: "c", shift: true, macOnly: true, action: (a) => !a.setupLocked && a.toggleChat() },
  { key: "[", shift: false, macOnly: true, action: (a) => a.goBack() },
  { key: "]", shift: false, macOnly: true, action: (a) => a.goForward() },
];

function matchShortcut(e: KeyboardEvent): Shortcut | undefined {
  if (!(isMac ? e.metaKey : e.ctrlKey) || e.altKey) return undefined;
  const key = e.key.toLowerCase();
  return SHORTCUTS.find((s) => s.key === key && s.shift === e.shiftKey && (isMac || !s.macOnly));
}

// Listens on the window in the capture phase, so a shortcut works inside a terminal and never reaches xterm. A matched
// key goes no further even when its action is refused.
export function useShortcuts(actions: ShortcutActions) {
  // Read by the listener, which is set up once.
  const current = useRef(actions);
  current.current = actions;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const shortcut = matchShortcut(e);
      if (!shortcut) return;
      e.preventDefault();
      e.stopPropagation();
      shortcut.action(current.current);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);
}
