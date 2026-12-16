import { Fragment } from "react/jsx-runtime";
import { baseName, unreadKey, type Worker } from "../util";
import { AgentIcon } from "../icons";
import { moveName } from "./trees";
import { Group } from "./Group";
import { type FileTrees } from "./types";
import { type RenameWorker, WorkerRow } from "./WorkerRow";

// The Agents group's dot: pulsing red while one is blocked, red while one asks, blue while one has something unread.
const pickAgentsDot = (running: Worker[], unread: Set<string>) =>
  running.some((w) => w.agent_blocked)
    ? "blocked"
    : running.some((w) => w.agent_asking)
      ? "asking"
      : running.some((w) => unread.has(unreadKey.worker(w.id)))
        ? "unread"
        : undefined;

type AgentsGroupProps = {
  project: string;
  running: Worker[];
  fetches: number;
  busy: boolean;
  unread: Set<string>;
  openWorker?: number | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  holdsTree: (path: string | null) => boolean;
  trees: FileTrees;
};

export function AgentsGroup({ project, running, fetches, busy, unread, openWorker, onWorker, onEndWorker, onRenameWorker, holdsTree, trees }: AgentsGroupProps) {
  const ordered = [...running.filter((w) => w.state !== "talking"), ...running.filter((w) => w.state === "talking")];
  return (
    <Group project={project} text="Agents" icon={<AgentIcon />} fetches={fetches} busy={busy} count={running.length} dot={pickAgentsDot(running, unread)}>
      <ul>
        {ordered.map((w) => (
          <Fragment key={`worker-${w.id}`}>
            <WorkerRow w={w} unread={unread.has(unreadKey.worker(w.id))} selected={openWorker === w.id} onWorker={onWorker} onEndWorker={onEndWorker} onRenameWorker={onRenameWorker} />
            {holdsTree(w.worktree) && [
              <li key="tree" className="item tree nested-tree" title={w.worktree!} style={{ viewTransitionName: moveName(w.worktree!) }}>
                {trees.expandLabel(w.worktree!, baseName(w.worktree!))}
              </li>,
              trees.fileTree(w.worktree!),
            ]}
          </Fragment>
        ))}
      </ul>
    </Group>
  );
}
