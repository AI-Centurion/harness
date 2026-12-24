import { useSyncExternalStore } from "react";

// The rows of the Work group that show what is under them, kept so that a restart shows the same ones: a pull request
// with its agents (`<project id>/<prKey>`) and an agent with its working tree (`<project id>/agent-<item id>`).
// shortcut: in the webview's localStorage, so the Mac and the phone each keep their own; a closed row's entry stays.
const EXPANDED_KEY = "expandedWorkRows";
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  window.addEventListener("storage", listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener("storage", listener);
  };
}

const read = () => localStorage.getItem(EXPANDED_KEY) ?? "[]";

export function toggleExpandedRow(name: string) {
  const expanded: string[] = JSON.parse(read());
  localStorage.setItem(EXPANDED_KEY, JSON.stringify(expanded.includes(name) ? expanded.filter((n) => n !== name) : [...expanded, name]));
  listeners.forEach((l) => l());
}

export const useExpandedRows = (): string[] => JSON.parse(useSyncExternalStore(subscribe, read));
