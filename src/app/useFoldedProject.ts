import { useState } from "react";

// Whether the selected project is folded in the sidebar; selecting another unfolds it. `foldProject` folds the project
// given, about to be selected or selected already, and with null unfolds.
export function useFoldedProject(selectedId: string | null) {
  const [foldedId, foldProject] = useState<string | null>(null);
  if (foldedId !== null && foldedId !== selectedId) foldProject(null);
  const folded = foldedId !== null && foldedId === selectedId;
  return { folded, foldProject, toggleFolded: () => foldProject(folded ? null : selectedId) };
}
