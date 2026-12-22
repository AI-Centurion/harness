import { useState } from "react";
import { tabDotLabel } from "../chat/ChatButton";
import { ContextButton } from "../chat/ContextButton";
import { type ChatProject } from "../chat/types";
import { SlackIcon } from "../icons";
import { channelName } from "./channelName";
import { SlackProjectsDialog } from "./SlackProjectsDialog";
import { type SlackThread } from "./types";

// A tab for each open Slack conversation, before the chats' tabs, with an orange dot while it has unread messages, red
// while its Claude waits on the user (its id is in `waiting`). The
// picked one carries its projects' button, which changes them, and the End button, which ends its Claude and
// closes it until a new mention opens it again.
export function SlackTabs({ threads, waiting, current, projects, onPick, onEnd, onProjects }: { threads: SlackThread[]; waiting: Set<number>; current: SlackThread | null; projects: ChatProject[]; onPick: (id: number) => void; onEnd: (id: number) => void; onProjects: (id: number, projects: string[]) => Promise<unknown> }) {
  const [choosing, setChoosing] = useState(false);
  const named = (t: SlackThread) => t.projects.map((id) => projects.find((p) => p.id === id)).filter((p) => p !== undefined);
  return (
    <>
      {threads.map((t) => {
        const picked = t.id === current?.id;
        return (
          <div key={t.id} className="chat-tab slack-tab" data-selected={picked}>
            <button role="tab" aria-selected={picked} className="chat-tab-pick" onClick={() => onPick(t.id)}>
              <SlackIcon />
              <span>{channelName(t)}</span>
              <TabDot unread={t.unread} claudeWaiting={waiting.has(t.id)} />
            </button>
            {picked && (
              <>
                <ContextButton named={named(t)} onClick={() => setChoosing(true)} />
                <button className="chat-tab-icon chat-end" aria-label={`End ${channelName(t)}`} title={t.agent_item === null ? "End: a new mention opens it again" : "End, with its Claude: a new mention opens it again"} onClick={() => onEnd(t.id)}>
                  ×
                </button>
              </>
            )}
          </div>
        );
      })}
      {choosing && current && <SlackProjectsDialog thread={current} projects={projects} onSave={(picked) => onProjects(current.id, picked)} onClose={() => setChoosing(false)} />}
    </>
  );
}

// The tab's dot, named for what it stands for: unread messages (orange), a waiting Claude (red), or both (red).
function TabDot({ unread, claudeWaiting }: { unread: number; claudeWaiting: boolean }) {
  const label = tabDotLabel(unread, claudeWaiting);
  return label ? <span className={claudeWaiting ? "chat-tab-dot claude-waiting" : "chat-tab-dot"} role="img" aria-label={label} /> : null;
}
