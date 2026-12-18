import { SlackIcon } from "../icons";
import { type SlackThread } from "./types";

// The pinned Slack row at the top of the sidebar: a heading that neither folds nor has a menu, and a button for each
// open Slack conversation, which opens its tab; the picked one is marked, an unread one carries a red dot.
export function SlackRow({ threads, current, onOpen }: { threads: SlackThread[]; current: SlackThread | null; onOpen: (id: number) => void }) {
  if (threads.length === 0) return null;
  return (
    <nav className="slack-row" aria-label="Slack">
      <h3 className="slack-row-title">
        <SlackIcon /> Slack
      </h3>
      <ul>
        {threads.map((t) => (
          <li key={t.id}>
            <button className="slack-row-thread" aria-current={t.id === current?.id} onClick={() => onOpen(t.id)}>
              <span>{t.channel_name}</span>
              {t.unread > 0 && <span className="chat-tab-dot" role="img" aria-label={`${t.unread} unread`} />}
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
