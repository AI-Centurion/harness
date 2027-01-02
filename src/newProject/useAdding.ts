import { useState } from "react";
import type { ContextProgress, ContextToAdd } from "../dialogs";

// Where one repository or folder is in being added: under way, in the project, or failed with its error.
export type AddState = { state: "adding" } | { state: "added" } | { state: "failed"; error: string };

// Adds repositories and folders to the project one at a time as they are picked, through `onAdd` (the Add project
// context dialog's adding, which clones a repository first), and keeps where each is, by `kind:value`. Each is added
// with the Show Dependabot pull requests box's choice at the time.
export function useAdding(onAdd: (items: ContextToAdd[], onProgress: ContextProgress) => Promise<void>) {
  const [states, setStates] = useState<Record<string, AddState>>({});
  const [added, setAdded] = useState<ContextToAdd[]>([]);
  const [dependabot, setDependabot] = useState(true);
  const key = (item: ContextToAdd) => `${item.kind}:${item.value}`;
  async function add(item: ContextToAdd) {
    const k = key(item);
    if (states[k]?.state === "adding" || states[k]?.state === "added") return;
    setStates((s) => ({ ...s, [k]: { state: "adding" } }));
    await onAdd([item.kind === "drive" ? item : { ...item, dependabot }], (_, error) => {
      setStates((s) => ({ ...s, [k]: error ? { state: "failed", error } : { state: "added" } }));
      if (!error) setAdded((list) => [...list, item]);
    });
  }
  return { add, added, dependabot, setDependabot, stateOf: (item: ContextToAdd): AddState | undefined => states[key(item)] };
}
export type Adding = ReturnType<typeof useAdding>;
