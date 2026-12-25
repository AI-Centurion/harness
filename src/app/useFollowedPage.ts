import { type MutableRefObject, useEffect, useLayoutEffect } from "react";
import { type Page, type PageDialog } from "../follow/messages";
import { setPage } from "../follow/publish";
import { useFollowSession, useIsFollowing } from "../follow/session";
import { type ArchiveTarget, type QueueItem, readView, type View } from "../util";
import { type Open } from "./useQueueState";

type Setter<T> = (value: T) => void;
type OpenDialogs = { settings: boolean; pair: boolean; switcher: boolean; project: Open["dialog"]; newItem: Open["newItem"]; deleteItem: QueueItem | null; archiveItem: QueueItem | null };
type FollowedPageInput = {
  selectedId: string | null;
  view: View | null;
  briefId: number | null;
  showBrief: boolean;
  archivedItem: { item: { id: number; deleted?: unknown } } | null;
  paneTerminal: string | null;
  dialogs: OpenDialogs;
  allQueue: QueueItem[];
  viewLoading: MutableRefObject<string | null>;
  briefNext: MutableRefObject<number | null>;
  setSelectedId: Setter<string | null>;
  setView: Setter<View | null>;
  setBriefId: Setter<number | null>;
  setShowBrief: Setter<boolean>;
  setArchiveTarget: Setter<ArchiveTarget | null>;
  closeArchived: () => void;
  setPaneTerminal: Setter<string | null>;
  setSettingsOpen: Setter<boolean>;
  setPairOpen: Setter<boolean>;
  setSwitcherOpen: Setter<boolean>;
  setDialog: Setter<Open["dialog"]>;
  setNewItemOpen: Setter<Open["newItem"]>;
  setDeleteItem: Setter<QueueItem | null>;
  setArchiveItem: Setter<QueueItem | null>;
};

// Keeps this window's page ready to present, and while it follows, shows the presenter's page in it.
export function useFollowedPage(p: FollowedPageInput) {
  const page: Page = {
    project: p.selectedId,
    view: p.view,
    brief: p.briefId,
    showBrief: p.showBrief,
    archived: p.archivedItem?.item.id ?? null,
    ...(p.archivedItem?.item.deleted ? { archivedDeleted: true } : {}),
    ...(p.paneTerminal && { terminal: p.paneTerminal }),
    ...dialogPart(p.dialogs),
  };
  useLayoutEffect(() => setPage(page));

  const presented = useFollowSession((s) => s.page);
  useEffect(() => {
    if (!presented) return;
    // A saved view still being read must not replace the presenter's.
    p.viewLoading.current = null;
    const view = readView(presented.view);
    const sameView = JSON.stringify(view) === JSON.stringify(p.view);
    // A change of project or view opens the brief in briefNext (useQueueState).
    if (!sameView || presented.project !== p.selectedId) p.briefNext.current = presented.brief;
    if (!sameView) p.setView(view);
    p.setSelectedId(presented.project);
    p.setBriefId(presented.brief);
    p.setShowBrief(presented.showBrief);
    if (presented.archived === null) p.closeArchived();
    else if (presented.archived !== page.archived) p.setArchiveTarget({ id: presented.archived, deleted: !!presented.archivedDeleted });
  }, [presented]);
  // After the page change above has closed the terminal of the page before.
  useEffect(() => {
    if (presented) p.setPaneTerminal(presented.terminal ?? null);
  }, [presented, p.view, p.briefId, p.showBrief, p.selectedId, page.archived]);

  function openDialogs(dialog?: PageDialog) {
    const itemOf = (kind: PageDialog["kind"]) => (dialog?.kind === kind && "item" in dialog && p.allQueue.find((i) => i.id === dialog.item)) || null;
    p.setSettingsOpen(dialog?.kind === "settings");
    p.setSwitcherOpen(dialog?.kind === "switcher");
    p.setPairOpen(false);
    p.setDialog(dialog?.kind === "project" ? (dialog.dialog as Open["dialog"]) : null);
    p.setNewItemOpen(dialog?.kind === "newItem" ? (dialog.talk ? "talk" : "item") : null);
    p.setDeleteItem(itemOf("deleteItem"));
    p.setArchiveItem(itemOf("archiveItem"));
  }
  const following = useIsFollowing();
  useEffect(() => {
    if (following) openDialogs(presented?.dialog);
  }, [following, presented]);
  // The presenter's dialogs close when following ends; the page stays.
  useEffect(() => (following ? () => openDialogs() : undefined), [following]);
}

function dialogPart({ settings, pair, switcher, project, newItem, deleteItem, archiveItem }: OpenDialogs): { dialog?: PageDialog } {
  if (project) return { dialog: { kind: "project", dialog: project } };
  if (newItem) return { dialog: { kind: "newItem", talk: newItem === "talk" } };
  if (deleteItem) return { dialog: { kind: "deleteItem", item: deleteItem.id } };
  if (archiveItem) return { dialog: { kind: "archiveItem", item: archiveItem.id } };
  if (settings) return { dialog: { kind: "settings" } };
  if (switcher) return { dialog: { kind: "switcher" } };
  // Its code lets a phone in, so it opens for nobody else.
  return pair ? { dialog: { kind: "other" } } : {};
}
