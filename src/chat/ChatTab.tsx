import { type ReactNode, useState } from "react";
import { TalkIcon } from "../icons";
import { NameField } from "../project";
import { useRefocus } from "../util";
import { type ChatInfo } from "./types";

export type RenameChat = (id: number, title: string) => Promise<string | null>;

export function ChatTab({ chat, selected, unread, onPick, onRename, children }: { chat: ChatInfo; selected: boolean; unread: number; onPick: () => void; onRename?: RenameChat; children: ReactNode }) {
  const [renaming, setRenaming] = useState(false);
  const tabFocus = useRefocus();
  const startRenaming = onRename && (() => setRenaming(true));

  function stopRenaming() {
    tabFocus.arm();
    setRenaming(false);
  }

  if (renaming)
    return (
      <NameField
        id={`rename-chat-${chat.id}`}
        label="Chat name"
        initial={chat.title}
        onSubmit={async (title) => {
          // The field opens only with onRename.
          const err = await onRename!(chat.id, title);
          if (!err) stopRenaming();
          return err;
        }}
        onCancel={stopRenaming}
      />
    );
  return (
    <div className="chat-tab" data-selected={selected}>
      <button
        ref={tabFocus.ref}
        role="tab"
        aria-selected={selected}
        className="chat-tab-pick"
        onClick={onPick}
        onDoubleClick={startRenaming}
        onKeyDown={(e) => {
          if (e.key === "F2" && startRenaming) {
            e.preventDefault();
            startRenaming();
          }
        }}
      >
        <TalkIcon />
        <span>{chat.title}</span>
        <UnreadDot unread={unread} />
      </button>
      {children}
    </div>
  );
}

// The orange dot of a chat with `unread` lines, naming how many; none without.
export const UnreadDot = ({ unread }: { unread: number }) => (unread > 0 ? <span className="chat-tab-dot" role="img" aria-label={`${unread} unread`} /> : null);
