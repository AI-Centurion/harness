import { useState } from "react";
import { invoke } from "../transport";
import { DictatedTextarea } from "../dictation";
import { useDraft } from "../util";

// Adds a comment to the Jira issue at `url`; the text is kept as a draft until Jira takes it.
export function JiraCommentBox({ project, url, onSent }: { project: string; url: string; onSent: () => void }) {
  const [text, setText] = useDraft(project, `jira-comment:${url}`);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const comment = text.trim();

  async function send() {
    setSending(true);
    setError(null);
    try {
      await invoke("comment_on_jira_issue", { url, body: comment });
      setText("");
      onSent();
    } catch (e) {
      setError(String(e));
    }
    setSending(false);
  }

  return (
    <div className="jira-comment-box">
      <DictatedTextarea aria-label="Add a comment" placeholder="Add a comment" value={text} readOnly={sending} onValue={setText} />
      {error && <p className="error">{error}</p>}
      <button disabled={!comment || sending} onClick={send}>
        {sending ? "Sending…" : "Comment"}
      </button>
    </div>
  );
}
