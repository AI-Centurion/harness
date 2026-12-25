import { type Project, type QueueItem, useDialogButton } from "../util";
import type { ChatStarter } from "../diff";
import { BriefChatDialog } from "./BriefChatDialog";
import { inNextOrOvernight } from "./queueSections";

// The Chat button for an item in review or waiting in Overnight, and the dialog it opens; nothing for any other item.
export function ChatButton({ item, projects, brief, chat, busy }: { item: QueueItem; projects: Project[]; brief: string | null; chat: ChatStarter; busy: boolean }) {
  const dialog = useDialogButton();
  if (item.state !== "review" && !(item.overnight && inNextOrOvernight(item))) return null;
  return (
    <>
      <button ref={dialog.button} disabled={busy} onClick={() => (chat.onOpen(), dialog.show())}>
        Chat
      </button>
      {dialog.open && <BriefChatDialog item={item} projects={projects} brief={brief} chat={chat} onClose={dialog.close} />}
    </>
  );
}
