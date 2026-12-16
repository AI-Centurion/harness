import { useEffect, useState } from "react";
import { PR_GROUPINGS, type PrGrouping } from "./groupPrs";

// How the list is grouped, chosen on its heading and kept per project across restarts.
export function usePrGrouping(project: string) {
  const groupingKey = `${project}/prGrouping`;
  const [grouping, setGrouping] = useState<PrGrouping>(() => {
    const g = localStorage.getItem(groupingKey);
    // "mergeable" was the Ready mode, which Files replaced.
    return PR_GROUPINGS.some(([m]) => m === g) ? (g as PrGrouping) : "files";
  });
  useEffect(() => localStorage.setItem(groupingKey, grouping), [groupingKey, grouping]);
  return [grouping, setGrouping] as const;
}
