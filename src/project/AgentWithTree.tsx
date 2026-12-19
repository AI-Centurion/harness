import { baseName, unreadKey, type Worker } from "../util";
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
  holdsTree: (path: string | null) => boolean;
  trees: FileTrees;
  // Whether the tree's row has a trash button, as in the WORK mockup.
  removable?: boolean;
};

// An agent's row, then the working tree it holds while Working trees is collapsed.
export function AgentWithTree({ w, unread, openWorker, onWorker, onEndWorker, onRenameWorker, holdsTree, trees, removable }: AgentRowProps & { w: Worker }) {
  return (
    <>
      <WorkerRow w={w} unread={unread.has(unreadKey.worker(w.id))} selected={openWorker === w.id} onWorker={onWorker} onEndWorker={onEndWorker} onRenameWorker={onRenameWorker} />
      {holdsTree(w.worktree) && [
        <li key="tree" className="item tree nested-tree" title={w.worktree!} style={{ viewTransitionName: moveName(w.worktree!) }}>
          {trees.expandLabel(w.worktree!, baseName(w.worktree!))}
          {removable && <RemoveButton label={`Remove ${baseName(w.worktree!)}`} />}
        </li>,
        trees.fileTree(w.worktree!),
      ]}
    </>
  );
}
