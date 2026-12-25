import { useEffect, useRef, type Dispatch, type SetStateAction } from "react";
import { invoke } from "../transport";
import { readView, type View } from "../util";
import { isFollowing } from "../follow/session";
import { type readSelection, SELECTION_KEY } from "./storedSelection";

// Saves the selection in this window's storage and each project's view on the back end, and shows a project's saved
// view again. `viewLoading` names the project whose saved view is being read; clearing it cancels that restore.
export function useSavedView({ saved, selectedId, view, briefId, setView }: { saved: ReturnType<typeof readSelection>; selectedId: string | null; view: View | null; briefId: number | null; setView: Dispatch<SetStateAction<View | null>> }) {
  // At start the view and queue item this window last showed open again, whatever another device saved for the project
  // since; the project's view on the back end fills in only when this window saved neither.
  const restoreAtStart = saved.view === null && saved.brief === null ? saved.project : null;
  // The project whose saved view is being read; its view is not saved meanwhile, so an empty one does not overwrite it.
  const viewLoading = useRef<string | null>(restoreAtStart);
  const selectedNow = useRef(selectedId);
  selectedNow.current = selectedId;
  // The pages a presenter shows are not this person's selection.
  useEffect(() => {
    if (isFollowing()) return;
    try {
      localStorage.setItem(SELECTION_KEY, JSON.stringify({ project: selectedId, view, brief: briefId }));
    } catch {}
  }, [selectedId, view, briefId]);
  useEffect(() => {
    if (selectedId && viewLoading.current !== selectedId && !isFollowing()) invoke("save_project_state", { id: selectedId, state: { view } }).catch(() => {});
  }, [selectedId, view]);
  // Shows the view last open in project `id`, on any device, when none is open; a view the user opened while it loaded
  // stays.
  // `unreadSession` names a view not to show because showing it would mark its session read.
  const restoreView = (id: string, unreadSession?: (view: View) => boolean) => {
    viewLoading.current = id;
    invoke<Record<string, unknown>>("get_project_state", { id })
      .then((s) => readView(s.view), () => null)
      .then((v) => {
        // Not when a tapped notification opened something since (viewLoading cleared).
        if (viewLoading.current !== id) return;
        viewLoading.current = null;
        if (selectedNow.current !== id) return;
        if (v && !unreadSession?.(v)) setView((cur) => cur ?? v);
      });
  };
  useEffect(() => {
    if (restoreAtStart) restoreView(restoreAtStart);
  }, []);
  return { viewLoading, restoreView };
}
