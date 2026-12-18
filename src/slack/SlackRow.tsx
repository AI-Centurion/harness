import { ConversationIcon, SlackIcon } from "../icons";
import { openAgent } from "../util";
import { channelName } from "./channelName";
import { type SlackThread } from "./types";

// The pinned Slack row at the top of the sidebar while Collaborate shows: a heading that neither folds nor has a menu,
// saying so while the sidebar lists only the open tab's projects (`filtered`), and a button for each open Slack
// conversation, which opens its tab, with its Claude under it once brought in. The heading opens the picked
// conversation's Claude, or its tab while it has none. `openItem`: the queue item the middle pane shows.
export function SlackRow({ threads, current, filtered, openItem, onOpen, onAgent }: { threads: SlackThread[]; current: SlackThread | null; filtered: boolean; openItem: number | null; onOpen: (id: number) => void; onAgent: () => void }) {
  if (threads.length === 0) return null;
  const openClaudeOrTab = (t: SlackThread) => {
    if (t.agent_item === null) return onOpen(t.id);
    openAgent(t.agent_item, t.projects[0]);
    onAgent();
  };
  return (
    <nav className="slack-row" aria-label="Slack">
      <h3 className="slack-row-title">
        <button onClick={() => openClaudeOrTab(current ?? threads[0])}>
          <SlackIcon /> {filtered ? "Slack filtered by chat context" : "Slack"}
        </button>
      </h3>
      <ul>
        {threads.map((t) => (
          <li key={t.id}>
            <button className="slack-row-thread" aria-current={t.id === current?.id} onClick={() => onOpen(t.id)}>
              <span>{channelName(t)}</span>
              {t.unread > 0 && <span className="chat-tab-dot" role="img" aria-label={`${t.unread} unread`} />}
            </button>
            {t.agent_item !== null && (
              <button className="slack-row-thread slack-row-agent" aria-current={t.agent_item === openItem} onClick={() => openClaudeOrTab(t)}>
                <ConversationIcon />
                <span>Claude</span>
              </button>
            )}
          </li>
        ))}
      </ul>
    </nav>
  );
}
