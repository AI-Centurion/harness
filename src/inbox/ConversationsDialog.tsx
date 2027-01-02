import { useEffect, useRef } from "react";
import { ConversationList } from "./ConversationList";
import type { Conversation } from "./types";

// Every conversation from the messaging services, also those with no tab: picking one opens its tab.
export function ConversationsDialog({ conversations, onOpen, onClose }: { conversations: Conversation[]; onOpen: (id: number) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect inbox-dialog" aria-labelledby="inbox-dialog-title" onClose={onClose}>
      <h2 id="inbox-dialog-title">Find a conversation or email</h2>
      <ConversationList conversations={conversations} onOpen={(id) => (onOpen(id), dialog.current?.close())} />
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}
