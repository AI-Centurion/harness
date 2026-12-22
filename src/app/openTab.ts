import { type ChatView, NO_CHATS, type SharedChatState, slackTabKey, type TabKey } from "../chat";

// The open Collaborate tab, a chat's or a Slack conversation's: its projects (`all`: every project), the view its
// chat's Claude last showed, the queue item of its Slack Claude, whose conversation useSlackClaudePane opens, and the
// open tabs of its kind.
export type OpenTab = { key: TabKey; all: boolean; projects: string[]; view: ChatView | null; slackClaude: number | null; sameKind: { id: TabKey }[] };

// The tab whose projects the queue and the main pane keep to; null while none does. An owner's does only while it
// shows; a guest's always. Until the chats are read, a Slack tab stands in for a chat's, so there is none.
export function openTab({ list, chatsOn, showing, current, slack }: SharedChatState, guest: boolean): OpenTab | null {
  if (list === NO_CHATS || !(guest || showing)) return null;
  if (slack.current) {
    const { id, projects, agent_item } = slack.current;
    return { key: slackTabKey(id), all: false, projects, view: null, slackClaude: agent_item, sameKind: slack.threads.map((t) => ({ id: slackTabKey(t.id) })) };
  }
  if (!chatsOn || !current) return null;
  return { key: current.id, all: !!current.all, projects: current.projects, view: current.view, slackClaude: null, sameKind: list.chats };
}
