import { tabDotLabel } from "../chat/ChatButton";
import { type CollaborateTab } from "../chat/collaborateTab";
import { GitHubIcon, JiraIcon, PullIcon } from "../icons";
import { type CommentThread } from "./types";

const END_TITLE = "End: a new comment from someone else opens it again";

// What a comment tab is called: the Jira key or the GitHub number, then the title.
export const commentTabName = (t: CommentThread) => `${t.source === "jira" ? t.item : `#${t.item}`} ${t.title}`;

// The icon of where the thread is: Jira, a GitHub issue or a GitHub pull request.
export const CommentSourceIcon = ({ thread }: { thread: CommentThread }) => (thread.source === "jira" ? <JiraIcon /> : thread.kind === "pull_request" ? <PullIcon /> : <GitHubIcon />);

// A tab for each open comment thread, to go beside the Slack and chat tabs, with an orange dot while it has unread
// comments. The picked one carries the End button, which closes it until a newer comment from someone else opens it
// again; its row in the more-chats dropdown has the End button too.
export function useCommentTabs({ threads, current, onPick, onEnd }: { threads: CommentThread[]; current: CommentThread | null; onPick: (id: number) => void; onEnd: (id: number) => void }) {
  return threads.map((t): CollaborateTab => {
    const picked = t.id === current?.id;
    const name = commentTabName(t);
    const dot = t.unread > 0 ? <span className="chat-tab-dot" role="img" aria-label={tabDotLabel(t.unread, null)} /> : null;
    return {
      key: `comments-${t.id}`,
      name,
      selected: picked,
      unread: t.unread > 0,
      tab: (
        <div className="chat-tab comment-tab" data-selected={picked}>
          <button role="tab" aria-selected={picked} className="chat-tab-pick" onClick={() => onPick(t.id)}>
            <CommentSourceIcon thread={t} />
            <span>{name}</span>
            {dot}
          </button>
          {picked && (
            <button className="chat-tab-icon chat-end" aria-label={`End ${name}`} title={END_TITLE} onClick={() => onEnd(t.id)}>
              ×
            </button>
          )}
        </div>
      ),
      dot,
      icon: <CommentSourceIcon thread={t} />,
      count: null,
      onPick: () => onPick(t.id),
      end: { label: `End ${name}`, title: END_TITLE, onEnd: () => onEnd(t.id) },
    };
  });
}
