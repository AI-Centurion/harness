import { type ChatView, inboxTabKey, NO_CHATS, type SharedChatState, slackTabKey, type TabKey } from "../chat";

// The open Collaborate tab, a chat's or a Slack, WhatsApp or text conversation's: its projects (`all`: every project), the view its
// chat's Claude last showed, the queue item of its conversation's Claude, which useClaudePane opens, and the
// open tabs of its kind.
export type OpenTab = { key: TabKey; all: boolean; projects: string[]; view: ChatView | null; claudeItem: number | null; openTabsOfKind: { id: TabKey }[] };

// The tab whose projects the queue and the main pane keep to; null while none does. An owner's does only while it
// shows; a guest's always. Until the chats are read, a Slack tab stands in for a chat's, so there is none. A comment
// thread's tab keeps to no projects, nor does a WhatsApp or text conversation's with none picked.
export function openTab({ list, chatsOn, showing, current, slack, comments, inbox }: SharedChatState, guest: boolean): OpenTab | null {
  if (list === NO_CHATS || !(guest || showing) || comments.current) return null;
  if (slack.current) {
    const { id, projects, agent_item } = slack.current;
    return { key: slackTabKey(id), all: false, projects, view: null, claudeItem: agent_item, openTabsOfKind: slack.threads.map((t) => ({ id: slackTabKey(t.id) })) };
  }
  if (inbox.current) {
    const { id, projects, agent_item } = inbox.current;
    if (!projects.length) return null;
    return { key: inboxTabKey(id), all: false, projects, view: null, claudeItem: agent_item, openTabsOfKind: inbox.tabs.map((c) => ({ id: inboxTabKey(c.id) })) };
  }
  if (!chatsOn || !current) return null;
  return { key: current.id, all: !!current.all, projects: current.projects, view: current.view, claudeItem: null, openTabsOfKind: list.chats };
}
