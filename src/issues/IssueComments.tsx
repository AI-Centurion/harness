import { openLink } from "../util/links";
import { useDescription } from "../diff/useDescription";
import { type IssueComment } from "./issues";
import { useFollowedState } from "../follow/screenStates";

// One comment: a single line cut off with an ellipsis until opened, then its formatted text.
function CommentRow({ comment, cwd }: { comment: IssueComment; cwd: string }) {
  const [open, setOpen] = useFollowedState(`issue-comment:${comment.url}`, false);
  const body = useDescription(comment.body, cwd);
  return (
    <li className="issue-comment" data-open={open}>
      <div className="issue-comment-head">
        <button className="issue-comment-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
          <strong>{comment.author}</strong> <span className="issue-comment-line">{comment.body}</span>
        </button>
        <button className="issue-reply" onClick={() => openLink(comment.url, true)}>
          Reply
        </button>
      </div>
      {open && <div className="issue-comment-body">{body}</div>}
    </li>
  );
}

export function IssueComments({ comments, cwd }: { comments: IssueComment[]; cwd: string }) {
  if (!comments.length) return null;
  return (
    <section aria-label="Comments">
      <h3>Comments</h3>
      <ul className="issue-comments">
        {comments.map((c) => (
          <CommentRow key={c.url} comment={c} cwd={cwd} />
        ))}
      </ul>
    </section>
  );
}
