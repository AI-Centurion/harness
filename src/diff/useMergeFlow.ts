import { useEffect, useState } from "react";
import { forgetMergedPr, useRefocus } from "../util";
import { type MergeState } from "./types";

// The merge's progress, its error, and the note a merge leaves (a clean-up step that failed). After a merge from this view:
// three seconds on the merged screen, then `onMerged`; a note stays until closed.
export function useMergeFlow(cwd: string, number: number, onMerged: () => void) {
  const [merge, setMerge] = useState<MergeState>("idle");
  // Bumped to reload the pull request at once.
  const [reload, setReload] = useState(0);
  // The head commit before the update; until GitHub shows a newer one, the loaded state is stale.
  const [updatedFrom, setUpdatedFrom] = useState("");
  const [mergeError, setMergeError] = useState<string | null>(null);
  const [mergeNote, setMergeNote] = useState("");
  const mergeFocus = useRefocus();
  const merged = merge === "merged";
  useEffect(() => {
    if (!merged || mergeNote) return;
    const timer = setTimeout(onMerged, 3000);
    return () => clearTimeout(timer);
  }, [merged, mergeNote]);
  const fail = (e: unknown) => {
    setMergeError(String(e));
    mergeFocus.arm();
    setMerge("idle");
  };
  // Every way a merge from this view ends merged comes through here.
  const finish = (note: string) => {
    forgetMergedPr(cwd, number);
    setMergeNote(note);
    setMerge("merged");
  };
  const reloadNow = () => setReload((n) => n + 1);
  return { cwd, number, merge, setMerge, reload, reloadNow, updatedFrom, setUpdatedFrom, mergeError, setMergeError, mergeNote, mergeFocus, merged, fail, finish };
}
export type MergeFlow = ReturnType<typeof useMergeFlow>;

export const joinNotes = (...notes: (string | undefined)[]) => notes.filter(Boolean).join(" ");
