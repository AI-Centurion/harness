import { type ReactNode } from "react";
import { type AssistantState } from "./useAssistantState";

// What stands between the user and Meta, under the conversation: its start failing, its start, or a question waiting
// in its terminal. Nothing once it has a pane to type into.
export function AssistantNotice({ error, session, state, onRetry, showTerminal }: {
  error: string | null;
  session: string | null;
  state: AssistantState | null;
  onRetry: () => void;
  showTerminal: ReactNode;
}) {
  if (error)
    return (
      <div className="log-send error" role="alert">
        Meta did not start: {error} <button className="close" onClick={onRetry}>Try again</button>
      </div>
    );
  if (!session)
    return (
      <p className="log-send muted" role="status">
        <span className="spinner" aria-hidden="true" /> Starting Meta…
      </p>
    );
  if (!state)
    return (
      <p className="log-send muted" role="status">
        Claude Code is starting. If it asks something first, such as whether to trust its folder or to sign in, answer
        it in the terminal. {showTerminal}
      </p>
    );
  if (!state.pane)
    return (
      <p className="log-send muted" role="status">
        Meta is waiting for an answer in its terminal: it asks before it archives a project, creates a GitHub
        repository or files a feature request, and Claude Code asks its own questions there too. Your message is kept
        until then. {showTerminal}
      </p>
    );
  return null;
}
