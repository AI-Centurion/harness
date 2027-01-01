import { type ChatView, NO_CHATS, type SharedChatState, slackTabKey, type TabKey } from "../chat";

// The open Collaborate tab, a chat's or a Slack conversation's: its projects (`all`: every project), the view its
// chat's Claude last showed, the queue item of its Slack Claude, whose conversation useSlackClaudePane opens, and the
// open tabs of its kind.
export type OpenTab = { key: TabKey; all: boolean; projects: string[]; view: ChatView | null; slackClaudeItem: number | null; openTabsOfKind: { id: TabKey }[] };

// The tab whose projects the queue and the main pane keep to; null while none does. An owner's does only while it
// shows; a guest's always. Until the chats are read, a Slack tab stands in for a chat's, so there is none. A comment
// thread's tab keeps to no projects.
export function openTab({ list, chatsOn, showing, current, slack, comments }: SharedChatState, guest: boolean): OpenTab | null {
  if (list === NO_CHATS || !(guest || showing) || comments.current) return null;
  if (slack.current) {
    const { id, projects, agent_item } = slack.current;
    return { key: slackTabKey(id), all: false, projects, view: null, slackClaudeItem: agent_item, openTabsOfKind: slack.threads.map((t) => ({ id: slackTabKey(t.id) })) };
  }
  if (!chatsOn || !current) return null;
  return { key: current.id, all: !!current.all, projects: current.projects, view: current.view, slackClaudeItem: null, openTabsOfKind: list.chats };
}
