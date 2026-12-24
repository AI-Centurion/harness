import { useEffect, useSyncExternalStore } from "react";
import { invoke } from "../transport";

// The rows of the Work group that show what is under them: a pull request with its agents (`<project id>/<prKey>`) and
// an agent with its working tree (`<project id>/agent-<item id>`). Kept in the database's settings table, so a restart
// shows the same ones, on the Mac and on the phone.
type ExpandedWorkRows = { rows: string[]; error: string | null };
let current: ExpandedWorkRows = { rows: [], error: null };
const listeners = new Set<() => void>();

function set(next: Partial<ExpandedWorkRows>) {
  current = { ...current, ...next };
  listeners.forEach((l) => l());
}

let loading: Promise<void> | undefined;

function load() {
  loading ??= invoke<string[]>("get_expanded_work_rows").then(
    (rows) => set({ rows, error: null }),
    (e) => {
      loading = undefined; // The next click or panel tries again.
      set({ error: `Could not load which rows are expanded: ${e}` });
    },
  );
  return loading;
}

// Waits for the database's rows, so that they do not undo a click made before they arrive.
export async function toggleExpandedWorkRow(row: string) {
  await load();
  const expanded = !current.rows.includes(row);
  set({ rows: expanded ? [...current.rows, row] : current.rows.filter((r) => r !== row) });
  invoke("save_expanded_work_row", { row, expanded }).then(
    () => current.error && set({ error: null }),
    (e) => set({ error: `Could not save which rows are expanded: ${e}` }),
  );
}

const subscribe = (l: () => void) => (listeners.add(l), () => void listeners.delete(l));

export function useExpandedWorkRows() {
  useEffect(() => void load(), []);
  return useSyncExternalStore(subscribe, () => current);
}
