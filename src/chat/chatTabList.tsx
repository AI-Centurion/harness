import { type ReactNode } from "react";
import { TalkIcon } from "../icons";
import { ChatTab, type RenameChat, UnreadDot } from "./ChatTab";
import { type CollaborateTab } from "./collaborateTab";
import { ProjectCount } from "./ContextButton";
import { contextProjects } from "./contextProjects";
import { type ChatInfo, type ChatProject } from "./types";

// A tab for each chat, the open one carrying `controls`. With `onRename` (the owner's), a double click or F2 renames a
// tab; with `onEnd` (the owner's too), a chat's row in the more-chats dropdown has an end button.
export function chatTabList({ chats, current, unread, projects, onPick, onRename, onEnd, controls }: { chats: ChatInfo[]; current: ChatInfo | null; unread: Record<number, number>; projects: ChatProject[]; onPick: (id: number) => void; onRename?: RenameChat; onEnd?: (chat: ChatInfo) => void; controls: ReactNode }): CollaborateTab[] {
  return chats.map((c) => {
    const selected = c.id === current?.id;
    const lines = unread[c.id] ?? 0;
    return {
      key: `chat-${c.id}`,
      name: c.title,
      selected,
      unread: lines > 0,
      tab: (
        <ChatTab chat={c} selected={selected} unread={lines} onPick={() => onPick(c.id)} onRename={onRename}>
          {selected && controls}
        </ChatTab>
      ),
      dot: <UnreadDot unread={lines} />,
      icon: <TalkIcon />,
      count: <ProjectCount all={c.all} named={contextProjects(c, projects)} />,
      onPick: () => onPick(c.id),
      end: onEnd && { label: `End ${c.title}`, title: "End chat", onEnd: () => onEnd(c) },
    };
  });
}
