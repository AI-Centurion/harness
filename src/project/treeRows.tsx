import { type Worker } from "../util";
import { isSlot, isTriageCopy, moveName, treeLabel } from "./trees";
import { type FileTrees, type FolderRepo } from "./types";

// A free slot of the pool stays on disk for its build folders but is not listed; a held one shows its holder's branch.
// The triage copy is never listed.
const findTreeHolder = (workers: Worker[], path: string) => workers.find((i) => i.worktree === path);
export const listShownTrees = (r: FolderRepo, workers: Worker[]) =>
  r.worktrees.filter((w) => !isTriageCopy(w.path) && (!isSlot(w.path) || findTreeHolder(workers, w.path)));
// A count shows once every folder has answered (an error lists no rows), not from the first one alone.
export const countOnceKnown = (known: boolean, n: number) => (known ? n : undefined);

// Whether a working tree shows under its agent: Working trees is collapsed and the tree is listed there.
export function makeHeldTreeTest(treesShut: boolean, repoList: FolderRepo[], workers: Worker[]) {
  return (path: string | null) => treesShut && !!path && repoList.some((r) => listShownTrees(r, workers).some((t) => t.path === path));
}

// With several folders, each folder's trees sit under its name.
export function renderTreeRows(repoList: FolderRepo[], multi: boolean, workers: Worker[], trees: FileTrees, label: (cwd: string) => string) {
  return repoList.flatMap((r) => {
    const listed = listShownTrees(r, workers);
    return [
      ...(multi && listed.length ? [<li key={"th" + r.cwd} className="file-context">{label(r.cwd)}</li>] : []),
      ...listed.flatMap((w) => [
        <li key={w.path} className={multi ? "item tree nested" : "item tree"} title={w.path} style={{ viewTransitionName: moveName(w.path) }}>
          {trees.expandLabel(w.path, treeLabel(w, findTreeHolder(workers, w.path)))}
        </li>,
        trees.fileTree(w.path),
      ]),
    ];
  });
}
