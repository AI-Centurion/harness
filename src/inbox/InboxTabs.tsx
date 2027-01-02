import { useState } from "react";
import { ClaudeTabDot } from "../chat/ClaudeTabDot";
import { type CollaborateTab } from "../chat/collaborateTab";
import { ContextButton, ProjectCount } from "../chat/ContextButton";
import { ConversationProjectsDialog } from "../chat/ConversationProjectsDialog";
import { type ClaudeNewsByTab } from "../chat/useClaudeNews";
import { type SlackProject } from "../slack/types";
import { ServiceIcon } from "./ServiceIcon";
import { type Conversation } from "./types";

type InboxTabsProps = { tabs: Conversation[]; current: Conversation | null; news: ClaudeNewsByTab; projects: SlackProject[]; onPick: (id: number) => void; onEnd: (id: number) => void; onProjects: (id: number, projects: string[]) => Promise<unknown>; onBringIn: (id: number) => Promise<unknown> };

// A tab for each open conversation from a messaging service, to go beside the Slack, comment and chat tabs, with a dot
// while it has unread messages or its Claude needs the user. The picked one carries its projects' button, which changes
// them, and the End button, as does its row in the more-chats dropdown. `dialog`: the projects' dialog, to draw outside
// the tab row. `pickProjectsAndBringIn` opens it for a conversation with no projects yet, and saving brings Claude in.
export function useInboxTabs({ tabs, current, news, projects, onPick, onEnd, onProjects, onBringIn }: InboxTabsProps) {
  const [choosing, setChoosing] = useState<"change" | "bring in" | null>(null);
  const named = (c: Conversation) => c.projects.flatMap((id) => projects.filter((p) => p.id === id));
  async function save(id: number, picked: string[]) {
    await onProjects(id, picked);
    if (choosing === "bring in" && picked.length) await onBringIn(id);
  }
  const collaborateTabs = tabs.map((c): CollaborateTab => {
    const picked = c.id === current?.id;
    const dot = <ClaudeTabDot conversation={c} news={news} />;
    const end = { label: `End ${c.name}`, title: c.agent_item === null ? "End: a new message opens it again" : "End, with its Claude: a new message opens it again", onEnd: () => onEnd(c.id) };
    return {
      key: `inbox-${c.id}`,
      name: c.name,
      selected: picked,
      unread: c.unread > 0 || news.waiting.has(c.id),
      tab: (
        <div className="chat-tab comment-tab" data-selected={picked}>
          <button role="tab" aria-selected={picked} className="chat-tab-pick" onClick={() => onPick(c.id)}>
            <ServiceIcon service={c.service} />
            <span>{c.name}</span>
            {dot}
          </button>
          {picked && (
            <>
              <ContextButton named={named(c)} onClick={() => setChoosing("change")} />
              <button className="chat-tab-icon chat-end" aria-label={end.label} title={end.title} onClick={end.onEnd}>
                ×
              </button>
            </>
          )}
        </div>
      ),
      dot,
      icon: <ServiceIcon service={c.service} />,
      count: <ProjectCount named={named(c)} />,
      onPick: () => onPick(c.id),
      end,
    };
  });
  const dialog = choosing && current && (
    <ConversationProjectsDialog name={current.name} start={current.projects} projects={projects} save={choosing === "bring in" ? "Bring in Claude" : "Save"} onSave={(picked) => save(current.id, picked)} onClose={() => setChoosing(null)} />
  );
  return { tabs: collaborateTabs, dialog, pickProjectsAndBringIn: () => setChoosing("bring in") };
}
