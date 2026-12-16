import { useEffect, useRef } from "react";
import { LogView } from "./LogView";
import { type AssistantState, useAssistantState } from "./useAssistantState";
import { AssistantNotice } from "./AssistantNotice";

// What the Assistant can do, from its tools (src-tauri/src/tools.rs), with instructions it would carry out.
const ASSISTANT_INTRO = (
  <div className="md">
    <p>
      Tell Harness what to do in your own words. It can create, rename and archive projects, add folders and GitHub
      repositories to their project context, make new folders inside the folders location set in Settings, add tasks to a
      project's queue and start conversations.
    </p>
    <p>For example:</p>
    <ul>
      <li>Create a project called Garden and add the repository my-name/garden to it.</li>
      <li>Add a task to Garden: fix the broken sign-in page.</li>
      <li>Make a new folder called taxes for the Taxes project.</li>
    </ul>
  </div>
);

// Whether Meta runs in a terminal pane, not in the background; its Show terminal button then sits in the bar.
const runsInTerminal = (session: string | null, state: AssistantState | null) =>
  !!session && !!state?.pane && !state.pane.startsWith("json:");

// Meta as LogView shows it: its transcript ("" before its first message), and whether it works.
function buildMetaLog(state: AssistantState | null) {
  const transcript = state?.transcript ?? "";
  return { transcript, agent: { name: "Meta", working: !!state?.working, pane: state?.pane ?? null } };
}

// The Assistant's page: its Claude Code session runs hidden in tmux (`session`, once started) and shows here as a
// conversation. Its terminal (App's SessionTerminal) is shown only to answer a question there; the conversation
// stays mounted meanwhile, so typed text is kept.
export function AssistantView({ session, error, onRetry, terminal, onTerminal }: {
  session: string | null;
  error: string | null;
  onRetry: () => void;
  terminal: boolean;
  onTerminal: (shown: boolean) => void;
}) {
  const el = useRef<HTMLDivElement>(null);
  const state = useAssistantState(session);
  useEffect(() => {
    if (!terminal) el.current?.querySelector("textarea")?.focus();
  }, [terminal]);

  const showTerminal = <button className="close" onClick={() => onTerminal(true)}>Show terminal</button>;
  const notice = <AssistantNotice error={error} session={session} state={state} onRetry={onRetry} showTerminal={showTerminal} />;
  const { transcript, agent } = buildMetaLog(state);

  return (
    <>
      {terminal && (
        <div className="log-bar">
          <button className="close" onClick={() => onTerminal(false)}>Back to conversation</button>
        </div>
      )}
      <div ref={el} className="pane" hidden={terminal}>
        <LogView
          sessionId={transcript}
          transcript={transcript}
          agent={agent}
          assistant={{ intro: ASSISTANT_INTRO, notice, bar: runsInTerminal(session, state) && showTerminal }}
        />
      </div>
    </>
  );
}
