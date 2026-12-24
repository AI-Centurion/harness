import { baseName, unreadKey, type Worker } from "../util";
import { moveName } from "./trees";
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
};

// An agent's row, then the working tree it holds while Working trees is collapsed.
export function AgentWithTree({ w, unread, openWorker, onWorker, onEndWorker, onRenameWorker, branchOf, holdsTree, trees }: AgentRowProps & { w: Worker }) {
  return (
    <>
      <WorkerRow w={w} unread={unread.has(unreadKey.worker(w.id))} selected={openWorker === w.id} onWorker={onWorker} onEndWorker={onEndWorker} onRenameWorker={onRenameWorker} branch={branchOf?.(w)} />
      {holdsTree(w.worktree) && [
        <li key="tree" className="item tree nested-tree" title={w.worktree!} style={{ viewTransitionName: moveName(w.worktree!) }}>
          {trees.expandLabel(w.worktree!, baseName(w.worktree!))}
        </li>,
        trees.fileTree(w.worktree!),
      ]}
    </>
  );
}
