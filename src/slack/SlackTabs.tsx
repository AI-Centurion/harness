import { SlackIcon } from "../icons";
import { type SlackThread } from "./types";

// A tab for each open Slack conversation, before the chats' tabs, with a red dot while it has unread messages; the
// picked one carries the End button, which closes it until a new mention opens it again.
export function SlackTabs({ threads, current, onPick, onEnd }: { threads: SlackThread[]; current: SlackThread | null; onPick: (id: number) => void; onEnd: (id: number) => void }) {
  return threads.map((t) => {
    const picked = t.id === current?.id;
    return (
      <div key={t.id} className="chat-tab slack-tab" data-selected={picked}>
        <button role="tab" aria-selected={picked} className="chat-tab-pick" onClick={() => onPick(t.id)}>
          <SlackIcon />
          <span>{t.channel_name}</span>
          {t.unread > 0 && <span className="chat-tab-dot" role="img" aria-label={`${t.unread} unread`} />}
        </button>
        {picked && (
          <button className="chat-tab-icon chat-end" aria-label={`End ${t.channel_name}`} title="End: a new mention opens it again" onClick={() => onEnd(t.id)}>
            ×
          </button>
        )}
      </div>
    );
  });
}
