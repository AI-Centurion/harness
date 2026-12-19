import { useSyncExternalStore } from "react";

// Settings' "Show the Work group" switch (`work_view`): the sidebar shows Work (WorkGroup.tsx) in place of Pull
// requests, Agents and Working trees. Set from get_settings when the app loads, and when the switch changes.
let on = false;
const listeners = new Set<() => void>();

export function setWorkView(next: boolean) {
  on = next;
  listeners.forEach((l) => l());
}

const subscribe = (l: () => void) => (listeners.add(l), () => void listeners.delete(l));

export const useWorkView = () => useSyncExternalStore(subscribe, () => on);
