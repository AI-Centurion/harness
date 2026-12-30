import { useState } from "react";
import { type ClaudeNews, tabDotLabel } from "../chat/ChatButton";
import { type CollaborateTab } from "../chat/collaborateTab";
import { ContextButton, ProjectCount } from "../chat/ContextButton";
import { type ChatProject } from "../chat/types";
import { SlackIcon } from "../icons";
import { tabName } from "./channelName";
import { SlackProjectsDialog } from "./SlackProjectsDialog";
import { type SlackThread } from "./types";

type SlackTabsProps = { threads: SlackThread[]; waiting: Set<number>; asking: Set<number>; finished: Set<number>; current: SlackThread | null; projects: ChatProject[]; onPick: (id: number) => void; onEnd: (id: number) => void; onProjects: (id: number, projects: string[]) => Promise<unknown> };

// A tab for each open Slack conversation, to go before the chats' tabs, with a dot: red while its id is in `waiting`
// (it has a Claude, and unread messages, or a Claude that asks, as its id in `asking` says, or one that finished since
// the tab was last open, in `finished`), else orange while it has unread messages. The picked one carries its projects'
// button, which changes them, and the End button, which ends its Claude and closes it until a new mention opens it
// again; a conversation's row in the more-chats dropdown has the End button too. `dialog`: the projects' dialog, to
// draw outside the tab row.
export function useSlackTabs({ threads, waiting, asking, finished, current, projects, onPick, onEnd, onProjects }: SlackTabsProps) {
  const [choosing, setChoosing] = useState(false);
  const named = (t: SlackThread) => t.projects.map((id) => projects.find((p) => p.id === id)).filter((p) => p !== undefined);
  const endTitle = (t: SlackThread) => (t.agent_item === null ? "End: a new mention opens it again" : "End, with its Claude: a new mention opens it again");
  const tabs = threads.map((t): CollaborateTab => {
    const picked = t.id === current?.id;
    const claudeNews: ClaudeNews = asking.has(t.id) ? "asking" : finished.has(t.id) ? "finished" : null;
    const dot = <TabDot unread={t.unread} claudeNews={claudeNews} red={waiting.has(t.id)} />;
    return {
      key: `slack-${t.id}`,
      name: tabName(t),
      selected: picked,
      unread: t.unread > 0 || waiting.has(t.id),
      tab: (
        <div className="chat-tab slack-tab" data-selected={picked}>
          <button role="tab" aria-selected={picked} className="chat-tab-pick" onClick={() => onPick(t.id)}>
            <SlackIcon />
            <span>{tabName(t)}</span>
            {dot}
          </button>
          {picked && (
            <>
              <ContextButton named={named(t)} onClick={() => setChoosing(true)} />
              <button className="chat-tab-icon chat-end" aria-label={`End ${tabName(t)}`} title={endTitle(t)} onClick={() => onEnd(t.id)}>
                ×
              </button>
            </>
          )}
        </div>
      ),
      dot,
      icon: <SlackIcon />,
      count: <ProjectCount named={named(t)} />,
      onPick: () => onPick(t.id),
      end: { label: `End ${tabName(t)}`, title: endTitle(t), onEnd: () => onEnd(t.id) },
    };
  });
  const dialog = choosing && current && <SlackProjectsDialog thread={current} projects={projects} onSave={(picked) => onProjects(current.id, picked)} onClose={() => setChoosing(false)} />;
  return { tabs, dialog };
}

// The tab's dot, named for what it stands for: unread messages, a Claude that asks or finished, or both; red when `red`.
function TabDot({ unread, claudeNews, red }: { unread: number; claudeNews: ClaudeNews; red: boolean }) {
  const label = tabDotLabel(unread, claudeNews);
  return label ? <span className={red ? "chat-tab-dot claude-needs-you" : "chat-tab-dot"} role="img" aria-label={label} /> : null;
}
