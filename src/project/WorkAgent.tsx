import { baseName, unreadKey, type Worker } from "../util";
import { TreeIcon } from "../icons";
import { type FileTrees } from "./types";
import { type RenameWorker, WorkerRow } from "./WorkerRow";

// What the Work group's agent rows need.
export type AgentRowProps = {
  unread: Set<string>;
  openWorker?: number | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  // The branch a conversation works on, shown as its name.
  branchOf?: (w: Worker) => string | undefined;
  trees: FileTrees;
};

type WorkAgentProps = Omit<AgentRowProps, "branchOf"> & {
  w: Worker;
  branch?: string;
  treeShown: boolean;
  onToggleTree: () => void;
};

// An agent in the Work group: its row, whose tree icon shows and hides the working tree the agent holds under it. A
// click on the working tree's name lists its files.
export function WorkAgent({ w, branch, unread, openWorker, trees, treeShown, onToggleTree, ...actions }: WorkAgentProps) {
  const label = `${treeShown ? "Hide" : "Show"} the working tree of ${w.label}`;
  return (
    <>
      <WorkerRow w={w} unread={unread.has(unreadKey.worker(w.id))} selected={openWorker === w.id} branch={branch} {...actions}>
        {w.worktree && (
          <button className="row-toggle" aria-expanded={treeShown} aria-label={label} title={label} onClick={onToggleTree}>
            <TreeIcon />
          </button>
        )}
      </WorkerRow>
      {w.worktree && (
        <li className="slide agent-tree" data-open={treeShown} inert={!treeShown}>
          <ul>
            <li className="item tree" title={w.worktree}>
              <TreeIcon />
              {trees.expandLabel(w.worktree, baseName(w.worktree))}
            </li>
            {trees.fileTree(w.worktree)}
          </ul>
        </li>
      )}
    </>
  );
}
