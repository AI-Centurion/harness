import { tabDotLabel } from "../chat/ChatButton";
import { type CollaborateTab } from "../chat/collaborateTab";
import { ServiceIcon } from "./ServiceIcon";
import { type Conversation } from "./types";

const END_TITLE = "End: a new message opens it again";

// A tab for each open conversation from a messaging service, to go beside the Slack, comment and chat tabs, with an orange dot while it
// has unread messages. The picked one carries the End button, as does its row in the more-chats dropdown.
export function useInboxTabs({ tabs, current, onPick, onEnd }: { tabs: Conversation[]; current: Conversation | null; onPick: (id: number) => void; onEnd: (id: number) => void }) {
  return tabs.map((c): CollaborateTab => {
    const picked = c.id === current?.id;
    const dot = c.unread > 0 ? <span className="chat-tab-dot" role="img" aria-label={tabDotLabel(c.unread, null)} /> : null;
    return {
      key: `inbox-${c.id}`,
      name: c.name,
      selected: picked,
      unread: c.unread > 0,
      tab: (
        <div className="chat-tab comment-tab" data-selected={picked}>
          <button role="tab" aria-selected={picked} className="chat-tab-pick" onClick={() => onPick(c.id)}>
            <ServiceIcon service={c.service} />
            <span>{c.name}</span>
            {dot}
          </button>
          {picked && (
            <button className="chat-tab-icon chat-end" aria-label={`End ${c.name}`} title={END_TITLE} onClick={() => onEnd(c.id)}>
              ×
            </button>
          )}
        </div>
      ),
      dot,
      icon: <ServiceIcon service={c.service} />,
      count: null,
      onPick: () => onPick(c.id),
      end: { label: `End ${c.name}`, title: END_TITLE, onEnd: () => onEnd(c.id) },
    };
  });
}
