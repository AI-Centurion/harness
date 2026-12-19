import { baseName, unreadKey, type Worker } from "../util";
import { TreeIcon } from "../icons";
import { moveName } from "./trees";
import { RemoveButton } from "./RemoveButton";
import { type FileTrees } from "./types";
import { type RenameWorker, WorkerRow } from "./WorkerRow";

// What an agent's row needs, in the Agents group or under its pull request.
export type AgentRowProps = {
  unread: Set<string>;
  openWorker?: number | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  // The branch a conversation works on, shown as its name.
  branchOf?: (w: Worker) => string | undefined;
  holdsTree: (path: string | null) => boolean;
  trees: FileTrees;
  // In the Work group the tree's row has the tree icon and a trash button.
  inWork?: boolean;
};

// An agent's row, then the working tree it holds while Working trees is collapsed.
export function AgentWithTree({ w, unread, openWorker, onWorker, onEndWorker, onRenameWorker, branchOf, holdsTree, trees, inWork }: AgentRowProps & { w: Worker }) {
  return (
    <>
      <WorkerRow w={w} unread={unread.has(unreadKey.worker(w.id))} selected={openWorker === w.id} onWorker={onWorker} onEndWorker={onEndWorker} onRenameWorker={onRenameWorker} branch={branchOf?.(w)} />
      {holdsTree(w.worktree) && [
        <li key="tree" className="item tree nested-tree" title={w.worktree!} style={{ viewTransitionName: moveName(w.worktree!) }}>
          {inWork && <TreeIcon />}
          {trees.expandLabel(w.worktree!, baseName(w.worktree!))}
          {inWork && <RemoveButton label={`Remove ${baseName(w.worktree!)}`} />}
        </li>,
        trees.fileTree(w.worktree!),
      ]}
    </>
  );
}
