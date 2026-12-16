import { type Project, type QueueItem, useDialogButton } from "../util";
import type { ChatStarter } from "../diff";
import { BriefChatDialog } from "./BriefChatDialog";

// A review item's Chat button, and the dialog it opens; nothing for an item in another state.
export function ChatButton({ item, projects, brief, chat, busy }: { item: QueueItem; projects: Project[]; brief: string | null; chat: ChatStarter; busy: boolean }) {
  const dialog = useDialogButton();
  if (item.state !== "review") return null;
  return (
    <>
      <button ref={dialog.button} disabled={busy} onClick={() => (chat.onOpen(), dialog.show())}>
        Chat
      </button>
      {dialog.open && <BriefChatDialog item={item} projects={projects} brief={brief} chat={chat} onClose={dialog.close} />}
    </>
  );
}
