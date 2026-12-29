import { useLayoutEffect, useRef } from "react";
import { StateMark, TimeTaken } from "../githubRuns/RunState";
import { RunsDropdown } from "../githubRuns/RunsDropdown";
import { useRepeatedCommand } from "../githubRuns/useRepeatedCommand";
import { useFollowedState } from "../follow/screenStates";

// A command the agent left running in the background (harness-core sessions/background.rs `BackgroundCommand`).
export type BackgroundCommand = { task_id: string; description: string; command: string | null; started_at: string };

const LIST_MS = 3000;
const OUTPUT_MS = 2000;

// The commands the agent of session `sessionId` (its transcript `transcript`) left running in the background:
// a button, there while one runs, that drops down the list of them. A click on one opens its latest output.
export function BackgroundCommandsMenu({ sessionId, transcript }: { sessionId: string; transcript: string }) {
  const agent = { sessionId, transcript };
  const commands = useRepeatedCommand<BackgroundCommand[]>("background_commands", agent, LIST_MS).answer ?? [];
  if (commands.length === 0) return null;
  const button = (
    <>
      <StateMark conclusion={null} />
      {commands.length} <span className="runs-dropdown-state">running</span> in the background ▾
    </>
  );
  return (
    <RunsDropdown followKey={`background-commands:${sessionId}`} label={`${commands.length} running in the background`} panelLabel="Running in the background" button={button}>
      {commands.map((command) => (
        <CommandEntry key={command.task_id} agent={agent} command={command} />
      ))}
    </RunsDropdown>
  );
}

// One command of the list: its description, command line and running time. A click opens its output below.
function CommandEntry({ agent, command }: { agent: { sessionId: string; transcript: string }; command: BackgroundCommand }) {
  const [open, setOpen] = useFollowedState(`background-command:${command.task_id}`, false);
  return (
    <li>
      <button className="run-row" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <StateMark conclusion={null} />
        <span className="background-command">
          <span className="background-command-description">{command.description}</span>
          {command.command && <code title={command.command}>{command.command}</code>}
        </span>
        <TimeTaken start={command.started_at} end={null} />
      </button>
      {open && (
        <div className="background-output">
          <CommandOutput {...agent} taskId={command.task_id} />
        </div>
      )}
    </li>
  );
}

// The end of what a background command has printed, read again while it is open, at its last lines.
function CommandOutput(command: { sessionId: string; transcript: string; taskId: string }) {
  const { answer: output, error } = useRepeatedCommand<string>("background_command_output", command, OUTPUT_MS);
  const text = useRef<HTMLPreElement>(null);
  useLayoutEffect(() => {
    if (text.current) text.current.scrollTop = text.current.scrollHeight;
  }, [output]);
  if (output === undefined) return error ? <p className="error">{error}</p> : <p className="muted">Loading the output…</p>;
  return (
    <pre ref={text} className="run-log" tabIndex={0} aria-label="Command output">
      {output || "No output yet."}
    </pre>
  );
}
