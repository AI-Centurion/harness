import { Fragment } from "react";
import { hhmm } from "../chat/format";
import { useDescription } from "../diff/useDescription";
import { day } from "../sharing";
import { openLink } from "../util/links";
import { CommentBox } from "./CommentBox";
import { CommentSourceIcon, commentTabName } from "./CommentTabs";
import { type CommentThread, type ThreadComment } from "./types";

// One comment: its author, its day and time, which link to it, and its text as Markdown, as the issue panes show it.
function CommentLine({ comment, firstUnread }: { comment: ThreadComment; firstUnread: boolean }) {
  const body = useDescription(comment.body, "");
  return (
    <li className="chat-line comment-line" data-mine={comment.mine} data-first-unread={firstUnread || undefined}>
      <div className="chat-meta">
        <span className="chat-name">{comment.author}</span>{" "}
        <a href={comment.url} onClick={(e) => (e.preventDefault(), openLink(comment.url, true))}>
          <time dateTime={comment.created_at}>
            {day(comment.created_at)} {hhmm(comment.created_at)}
          </time>
        </a>
      </div>
      <div className="chat-text comment-text">{body}</div>
    </li>
  );
}

// A comment thread: its title, which opens the item in the browser, its comments oldest first with the first that was
// unread when it showed (`firstUnreadId`) marked, and a box that posts the user's reply (`onReply`). The box keeps each
// thread's draft apart, and keeps the text while posting fails.
export function CommentThreadView({ thread, comments, firstUnreadId, onReply }: { thread: CommentThread; comments: ThreadComment[]; firstUnreadId: string | null | undefined; onReply: (text: string) => Promise<unknown> }) {
  return (
    <>
      <p className="comment-about">
        <CommentSourceIcon thread={thread} />
        <a href={thread.url} onClick={(e) => (e.preventDefault(), openLink(thread.url, true))}>
          {commentTabName(thread)}
        </a>
      </p>
      <ol className="chat-messages comment-messages">
        {comments.map((c) => (
          <Fragment key={c.id}>
            {c.id === firstUnreadId && (
              <li className="comment-new" role="separator">
                new
              </li>
            )}
            <CommentLine comment={c} firstUnread={c.id === firstUnreadId} />
          </Fragment>
        ))}
      </ol>
      <CommentBox key={thread.id} project={thread.project} draftKey={`comment-thread:${thread.source}:${thread.place}:${thread.item}`} onSend={onReply} />
    </>
  );
}
