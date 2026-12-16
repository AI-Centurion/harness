import { type Dispatch, type MutableRefObject, type SetStateAction, useEffect, useRef } from "react";
import { type ChatInfo, type ChatShown, type ChatView, chatShownIn, followView, rememberChatShown } from "../chat";
import { type Project, type QueueItem, readView, type View } from "../util";

// The project a chat's view is in, when the view names it: a project's page or metrics, or an item in the queue.
export function chatViewProject(view: ChatView, allQueue: QueueItem[]): string | null {
  if (view.kind === "project" || view.kind === "metrics") return view.key;
  if (view.kind === "brief") return allQueue.find((i) => String(i.id) === view.key)?.project_id ?? null;
  return null;
}

// Keeps the queue and the main pane on the open chat's projects (`chat`: null when no chat shows). A switch to another
// chat shows what that chat last showed while it was open, else the project of the view its Claude last showed, else
// its first project; an owner whose new chat has no projects keeps the one shown. At the first chat read, when a
// minimised chat opens again, and whenever the one shown leaves the chat, a project outside the chat moves to what the
// chat last showed, else its first project; a project in the chat picked by hand stays. A guest reads only the open
// chat's projects, and nothing when the chat has none.
export function useChatSwitch({ chat, chats, guest, active, allQueue, selectedId, view, briefId, showBrief, briefNext, viewLoading, setSelectedId, setView, setBriefId, setShowBrief, closeArchived, openChatProject }: {
  chat: ChatInfo | null;
  chats: ChatInfo[];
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
  const chatId = chat?.id ?? null;
  const scope = chat?.all ? active.map((p) => p.id) : (chat?.projects ?? []);
  const canShow = (id: string) => scope.includes(id) && active.some((p) => p.id === id);
  const first = scope.find(canShow) ?? null;
  // The chat whose projects show; it differs from `chatId` only between a switch and the effect that follows it. What
  // shows when the chats first read is the first chat's.
  const shownChat = useRef<number | null>(null);
  useEffect(() => {
    const switching = shownChat.current !== null && shownChat.current !== chatId;
    // A project outside the chat is about to move into it (keepInChat), so it is not what the chat shows.
    if (chatId === null || switching || !selectedId || !canShow(selectedId)) return;
    rememberChatShown(chatId, { project: selectedId, view, brief: briefId, showBrief }, chats);
  }, [chatId, selectedId, view, briefId, showBrief]);

  // Closes what the old chat had open in the main pane.
  const closeShown = () => {
    setBriefId(null);
    setShowBrief(false);
    closeArchived();
  };
  const showAgain = (shown: ChatShown) => {
    closeShown();
    // A saved view still being read for the old chat's project must not replace the one restored here.
    viewLoading.current = null;
    const restored = readView(shown.view);
    setSelectedId(shown.project);
    setView(restored);
    setShowBrief(shown.showBrief);
    // A change of project or view opens briefNext (useQueueState); with neither, the item opens at once.
    if (shown.project === selectedId && !restored && !view) setBriefId(shown.brief);
    else briefNext.current = shown.brief;
  };
  const switchTo = (chat: ChatInfo) => {
    const shown = chatShownIn(chat.id);
    if (shown && canShow(shown.project)) return showAgain(shown);
    if (!first && !guest) return;
    closeShown();
    const followed = chat.view && chatViewProject(chat.view, allQueue);
    if (chat.view && followed && canShow(followed)) followView(chat.view);
    else if (first) openChatProject(first);
    else showNone();
  };
  const showNone = () => {
    setSelectedId(null);
    setView(null);
  };
  // The pane never shows a project outside the open chat: it shows what the chat last showed, else its first project.
  // A guest whose chat has no projects sees none; an owner keeps the one shown.
  const keepInChat = (chat: ChatInfo) => {
    if (scope.includes(selectedId ?? "") || first === selectedId) return;
    if (guest) {
      setSelectedId(first);
      setView(null);
      return;
    }
    const shown = chatShownIn(chat.id);
    if (shown && canShow(shown.project)) return showAgain(shown);
    if (!first) return;
    closeShown();
    openChatProject(first);
  };
  useEffect(() => {
    const from = shownChat.current;
    shownChat.current = chatId;
    if (!chat) return;
    if (from !== null && from !== chatId) switchTo(chat);
    else keepInChat(chat);
  }, [chatId, scope.join("\n"), first]);
}
