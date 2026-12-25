import { type Project, type QueueItem, useDialogButton } from "../util";
import type { ChatStarter } from "../diff";
import { BriefChatDialog } from "./BriefChatDialog";

// The Chat button for a queue item in any state, and the dialog it opens.
export function ChatButton({ item, projects, brief, chat, busy }: { item: QueueItem; projects: Project[]; brief: string | null; chat: ChatStarter; busy: boolean }) {
  const dialog = useDialogButton();
  return (
    <>
      <button ref={dialog.button} disabled={busy} onClick={() => (chat.onOpen(), dialog.show())}>
        Chat
      </button>
      {dialog.open && <BriefChatDialog item={item} projects={projects} brief={brief} chat={chat} onClose={dialog.close} />}
    </>
  );
}
