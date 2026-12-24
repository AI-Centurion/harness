import { baseName, unreadKey, type Worker } from "../util";
import { TreeIcon } from "../icons";
import { type AgentRowProps } from "./AgentWithTree";
import { WorkerRow } from "./WorkerRow";

type WorkAgentProps = Omit<AgentRowProps, "holdsTree" | "branchOf"> & {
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
