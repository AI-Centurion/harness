import { type Dispatch, type MutableRefObject, type SetStateAction, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type ChatShown, type ChatView, chatShownIn, followView, rememberChatShown, type TabKey, tabKind } from "../chat";
import { type Project, type QueueItem, readView, type View } from "../util";
import { type OpenTab } from "./openTab";
import { useFoldedProject } from "./useFoldedProject";
import { useFollowedValue } from "../follow/screenStates";
import { isFollowing } from "../follow/session";

// The project a chat's view is in, when the view names it: a project's page or metrics, or an item in the queue.
export function chatViewProject(view: ChatView, allQueue: QueueItem[]): string | null {
  if (view.kind === "project" || view.kind === "metrics") return view.key;
  if (view.kind === "brief") return allQueue.find((i) => String(i.id) === view.key)?.project_id ?? null;
  return null;
}

// Keeps the queue and the main pane on the open Collaborate tab's projects (`tab`: null when none shows or the projects
// are not read yet), and holds whether the selected project is folded in the sidebar.
// - A switch to another tab, a chat's or a conversation's, shows what that tab last showed while it was open, the
//   project folded if it was. A tab that never showed one of its projects, or whose project has left it, opens the
//   project of the view its chat's Claude last showed, else the first in the sidebar, unfolded.
// - At the first read, when a minimised tab opens again, and when the project shown leaves the tab, a project in the
//   tab stays, and one outside it moves as in a switch.
// - A Slack, WhatsApp or text tab with a Claude leaves the pane to that Claude's conversation, which useClaudePane
//   opens. While such a tab stays open, what a notification or a link opened outside its projects stays too.
// - In a tab with no projects, an owner keeps the project shown and a guest sees none.
export function useChatSwitch({ tab, guest, active, allQueue, selectedId, view, briefId, showBrief, briefNext, viewLoading, setSelectedId, setView, setBriefId, setShowBrief, closeArchived, openChatProject }: {
  tab: OpenTab | null;
  guest: boolean;
  active: Project[];
  allQueue: QueueItem[];
  selectedId: string | null;
  view: View | null;
  briefId: number | null;
  showBrief: boolean;
  briefNext: MutableRefObject<number | null>;
  viewLoading: MutableRefObject<string | null>;
  setSelectedId: Dispatch<SetStateAction<string | null>>;
  setView: Dispatch<SetStateAction<View | null>>;
  setBriefId: Dispatch<SetStateAction<number | null>>;
  setShowBrief: Dispatch<SetStateAction<boolean>>;
  closeArchived: () => void;
  openChatProject: (id: string) => void;
}) {
  const { folded, foldProject, toggleFolded } = useFoldedProject(selectedId);
  const key = tab?.key ?? null;
  const scope = tab?.all ? active.map((p) => p.id) : (tab?.projects ?? []);
  const scopeIds = scope.join("\n");
  const canShow = (id: string) => scope.includes(id) && active.some((p) => p.id === id);
  const first = active.find((p) => scope.includes(p.id))?.id ?? null;
  // The tab the pane was last moved to; it stays while the tab is minimised, and differs from `key` between a switch
  // and the render that shows the new tab's project.
  const [shownTab, setShownTab] = useState<TabKey | null>(null);
  useEffect(() => {
    if (isFollowing() || !tab || shownTab !== tab.key || !selectedId || !canShow(selectedId)) return;
    rememberChatShown(tab.key, { project: selectedId, view, brief: briefId, showBrief, folded }, tab.openTabsOfKind);
  }, [key, shownTab, scopeIds, selectedId, view, briefId, showBrief, folded]);

  // Closes what the old tab had open in the main pane.
  const closeShown = () => {
    setBriefId(null);
    setShowBrief(false);
    closeArchived();
  };
  const showAgain = (shown: ChatShown) => {
    closeShown();
    // A saved view still being read for the old tab's project must not replace the one restored here.
    viewLoading.current = null;
    const restored = readView(shown.view);
    setSelectedId(shown.project);
    setView(restored);
    setShowBrief(shown.showBrief);
    // A change of project or view opens briefNext (useQueueState); with neither, the item opens at once.
    if (shown.project === selectedId && !restored && !view) setBriefId(shown.brief);
    else briefNext.current = shown.brief;
  };
  const showNone = () => {
    setSelectedId(null);
    setView(null);
  };
  const foldAsIn = (shown: ChatShown | null) => foldProject(shown?.folded ? shown.project : null);
  // What an owner's tab with no projects left in the pane, until its projects arrive.
  const keptPane = useRef<{ project: string | null; view: View | null; brief: number | null } | null>(null);
  const moveTo = (tab: OpenTab, shown: ChatShown | null) => {
    if (!first && !guest) {
      keptPane.current = { project: selectedId, view, brief: briefId };
      return;
    }
    foldAsIn(shown);
    if (shown && canShow(shown.project)) return showAgain(shown);
    closeShown();
    const followed = tab.view && chatViewProject(tab.view, allQueue);
    if (tab.view && followed && canShow(followed)) followView(tab.view);
    else if (first) openChatProject(first);
    else showNone();
  };
  // Whether the pane still shows what the open tab put or left there, not what a notification or a link opened.
  const untouched = (shown: ChatShown | null) => {
    const kept = keptPane.current;
    return shown?.project === selectedId || (kept?.project === selectedId && kept.view === view && kept.brief === briefId);
  };

  // The open tab at the last run: null while minimised, and the same when only the tab's projects changed.
  const lastKey = useRef<TabKey | null>(null);
  // A layout effect, so the move is done before the user can click another tab.
  useLayoutEffect(() => {
    const opened = lastKey.current !== key;
    lastKey.current = key;
    if (opened) keptPane.current = null;
    if (!tab || isFollowing()) return;
    setShownTab(tab.key);
    const shown = chatShownIn(tab.key);
    const switched = shownTab !== null && shownTab !== tab.key;
    const stays = !switched && scope.includes(selectedId ?? "");
    if (stays || tab.claudeItem !== null) {
      if (shownTab !== tab.key) foldAsIn(shown);
      return;
    }
    if (tabKind(tab.key) !== "chat" && !opened && !untouched(shown)) return;
    moveTo(tab, shown);
  }, [key, scopeIds, first]);

  return { folded: useFollowedValue("project-folded", folded, { ownerOnly: true }), toggleFolded };
}
