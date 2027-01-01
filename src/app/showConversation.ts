import type { Dispatch, MutableRefObject, SetStateAction } from "react";
import { invoke } from "../transport";
import type { QueueItem } from "../util";
import type { View } from "../util/view";

type Setter<T> = Dispatch<SetStateAction<T>>;

export type ShowConversationDeps = {
  load: (quiet?: boolean) => unknown;
  briefNext: MutableRefObject<number | null>;
  setAllQueue: Setter<QueueItem[]>;
  setSelectedId: Setter<string | null>;
  setView: Setter<View | null>;
  setBriefId: Setter<number | null>;
  setShowBrief: Setter<boolean>;
  setQueueError: Setter<string | null>;
  closeNav: () => void;
};

// Opens a conversation the back end just started or found, in its project, whether the sidebar lists that project or
// not. The project list loads again first, as starting one may have made its project.
export async function showConversation(d: ShowConversationDeps, item: QueueItem) {
  d.setQueueError(null);
  d.setAllQueue((w) => (w.some((i) => i.id === item.id) ? w : [...w, item]));
  await d.load(true);
  // The selection change closes the brief unless it is the next one.
  d.briefNext.current = item.id;
  d.setSelectedId(item.project_id);
  d.setView(null);
  d.setBriefId(item.id);
  d.setShowBrief(false);
  d.closeNav();
}

// A button's click handler that runs `cmd`, which answers with a conversation, and opens that conversation.
export function conversationOpener(d: ShowConversationDeps, cmd: string) {
  return async () => {
    try {
      await showConversation(d, await invoke<QueueItem>(cmd));
    } catch (e) {
      d.setQueueError(String(e));
    }
  };
}
