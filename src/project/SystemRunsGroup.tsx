import { usePoll, type View } from "../util";
import { QueueIcon } from "../icons";
import { AgentLine } from "./AgentLine";
import { Group } from "./Group";
import { RoleIcon } from "./RoleIcon";

// One one-shot helper run in the System project (system_runs.rs): the role that ran, what it ran on, and the Claude
// Code session whose transcript it left.
export type SystemRun = { id: number; role: string; title: string; session_id: string; started_at: string; ended_at: string | null; error: string | null };

// The System project's Runs: each triager, judge, context mapper and Slack triager run, newest first. Picking one
// shows its transcript.
export function SystemRunsGroup({ project, open, rowKey, view, onView }: { project: string; open: boolean; rowKey: string; view: View | null; onView: (v: View) => void }) {
  const [result, fetches, busy] = usePoll<SystemRun[]>("list_system_runs", "", open, 15000);
  const runs = Array.isArray(result) ? result : [];
  const current = view?.session === rowKey ? view.run : undefined;
  return (
    <Group project={project} text="Runs" icon={<QueueIcon />} fetches={fetches} busy={busy} count={Array.isArray(result) ? runs.length : undefined}>
      <ul>
        {runs.map((r) => (
          <li key={r.id} className="agent-row" title={r.error ?? undefined}>
            <AgentLine
              name={r.title}
              working={!r.ended_at}
              kind={<RoleIcon role={r.role} />}
              selected={current === r.session_id}
              onSelect={() => onView({ session: rowKey, run: r.session_id, label: r.title })}
            />
          </li>
        ))}
      </ul>
    </Group>
  );
}
