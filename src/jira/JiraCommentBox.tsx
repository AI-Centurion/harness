import { CommentBox } from "../comments/CommentBox";
import { invoke } from "../transport";

// Adds a comment to the Jira issue at `url`; the text is kept as a draft until Jira takes it.
export function JiraCommentBox({ project, url, onSent }: { project: string; url: string; onSent: () => void }) {
  return <CommentBox project={project} draftKey={`jira-comment:${url}`} onSend={(body) => invoke("comment_on_jira_issue", { url, body })} onSent={onSent} />;
}
