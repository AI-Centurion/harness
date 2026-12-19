import { type ReactNode } from "react";
import { type ChatInfo } from "./types";
import { ChatTab, type RenameChat } from "./ChatTab";

// A tab for each chat, with an orange dot on one with unread lines; the open tab carries `children`, its controls, beside
// the tab button so a click on one does not pick the tab. With `onRename` (the owner's), a double click or F2 turns a
// tab into a field that renames it. `before`: tabs ahead of the chats', the Slack conversations'.
export function ChatTabs({ chats, current, unread, onPick, onRename, before, children }: { chats: ChatInfo[]; current: ChatInfo | null; unread: Record<number, number>; onPick: (id: number) => void; onRename?: RenameChat; before?: ReactNode; children: ReactNode }) {
  return (
    <div className="chat-tabs" role="tablist" aria-label="Chats">
      {before}
      {chats.map((c) => {
        const picked = c.id === current?.id;
        return (
          <ChatTab key={c.id} chat={c} selected={picked} unread={unread[c.id] ?? 0} onPick={() => onPick(c.id)} onRename={onRename}>
            {picked && children}
          </ChatTab>
        );
      })}
    </div>
  );
}
