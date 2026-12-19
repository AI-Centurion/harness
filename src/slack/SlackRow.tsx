import { SlackIcon } from "../icons";
import { openAgent } from "../util";
import { type SlackThread } from "./types";

// The pinned Slack row at the top of the sidebar while Collaborate shows: a heading that neither folds nor has a menu,
// saying so while the sidebar lists only the open tab's projects (`filtered`). It opens the picked conversation's
// Claude, or its tab while it has none, and is marked current while that Claude is the open item.
// `openItem`: the queue item the middle pane shows.
export function SlackRow({ threads, current, filtered, openItem, onOpen, onAgent }: { threads: SlackThread[]; current: SlackThread | null; filtered: boolean; openItem: number | null; onOpen: (id: number) => void; onAgent: () => void }) {
  if (threads.length === 0) return null;
  const picked = current ?? threads[0];
  const openClaudeOrTab = () => {
    if (picked.agent_item === null) return onOpen(picked.id);
    openAgent(picked.agent_item, picked.projects[0]);
    onAgent();
  };
  return (
    <nav className="slack-row" aria-label="Slack">
      <h3 className="slack-row-title">
        <button aria-current={picked.agent_item !== null && picked.agent_item === openItem} onClick={openClaudeOrTab}>
          <SlackIcon /> {filtered ? "Slack filtered by chat context" : "Slack view"}
        </button>
      </h3>
    </nav>
  );
}
