import { useState } from "react";
import { type ContextProgress, type ContextToAdd, markProgress, type Staged } from "./staged";

// The list with `item` added, unless it is on the list already or is a folder already in the project's context.
function stageItem(list: Staged[], item: ContextToAdd, contexts: string[]) {
  const listed = list.some((s) => s.kind === item.kind && s.value === item.value);
  return listed || (item.kind === "folder" && contexts.includes(item.value)) ? list : [...list, item];
}

// The Add project context dialog's list and its adding: what is on it, each item's Dependabot choice, and `submit`,
// which adds the list through `onAdd`, calls `onAllAdded` once every item is in, and otherwise keeps the failed ones.
export function useStagedList(
  contexts: string[],
  onAdd: (items: ContextToAdd[], onProgress: ContextProgress) => Promise<void>,
  onAllAdded: () => void,
) {
  const [staged, setStaged] = useState<Staged[]>([]);
  const [adding, setAdding] = useState(false);

  function stage(item: ContextToAdd) {
    if (!adding) setStaged((list) => stageItem(list, item.kind === "drive" ? item : { ...item, dependabot: true }, contexts));
  }

  function unstage(index: number) {
    setStaged((list) => list.filter((_, i) => i !== index));
  }

  function setDependabot(index: number, dependabot: boolean) {
    setStaged((list) => list.map((s, i) => (i === index ? { ...s, dependabot } : s)));
  }

  // The folders the Folder tab leaves out: those in the project's context already, and those on the list.
  const excluded = [...contexts, ...staged.filter((s) => s.kind === "folder").map((s) => s.value)];

  async function submit() {
    const items = staged.map(({ kind, value, dependabot, driveItem }): ContextToAdd => ({ kind, value, dependabot, driveItem }));
    setAdding(true);
    setStaged(items.map((s, i) => (i === 0 ? { ...s, state: "adding" } : s)));
    const failed: Staged[] = [];
    await onAdd(items, (index, error) => {
      if (error) failed.push({ ...items[index], error });
      setStaged((list) => markProgress(list, index, error));
    });
    if (!failed.length) return onAllAdded();
    setStaged(failed);
    setAdding(false);
  }

  return { staged, adding, excluded, stage, unstage, setDependabot, submit };
}
