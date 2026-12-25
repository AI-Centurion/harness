import { baseName, prCache, type View } from "../util";
import { BranchFileTree, type ChangedFile, toggled } from "../files";
import { formatBranchKey } from "./nestPrs";
import { type FolderRepo } from "./types";
import { useFollowedSet } from "../follow/screenStates";

// The pull request row stands for its branch; while pull requests load or fail, all branches show.
// shortcut: a pull request from a fork with the same branch name also hides the local branch.
export const listBranches = (repoList: FolderRepo[]) =>
  repoList.flatMap((r) => r.branches.filter((b) => !prCache.get(r.cwd)?.some((p) => p.headRefName === b.name)).map((b) => ({ cwd: r.cwd, name: b.name })));

// The main area showing the diff of `file` on branch `name` of the repository at `cwd`.
const branchFileView = (rowKey: string, cwd: string, name: string, file: ChangedFile): View => ({
  session: rowKey,
  cwd,
  branch: name,
  file: file.path,
  from: file.status === "renamed" ? file.from : undefined,
  label: `${baseName(file.path)} on ${name}`,
});

type BranchRowsProps = { branches: { cwd: string; name: string }[]; pre: (cwd: string) => string; rowKey: string; view: View | null; onView: (v: View) => void };

// The Branches group's rows: a branch's name shows or hides the files it changed; a file shows its diff in the main area.
export function BranchRows({ branches, pre, rowKey, view, onView }: BranchRowsProps) {
  const [expanded, setExpanded] = useFollowedSet(`branches:${rowKey}`, [], { ownerOnly: true });
  return (
    <ul>
      {branches.flatMap(({ cwd, name }) => {
        const key = formatBranchKey(cwd, name);
        const on = expanded.has(key);
        const label = `${on ? "Hide" : "Show"} the files changed on ${name}`;
        const current = view?.session === rowKey && view.cwd === cwd && view.branch === name ? view.file : undefined;
        return [
          <li key={key} className="item branch" title={name}>
            <button className="label toggle" aria-expanded={on} aria-label={label} title={label} onClick={() => setExpanded((s) => toggled(s, key))}>
              {`${pre(cwd)}${name}`}
            </button>
          </li>,
          on && (
            <li key={`${key}\nfiles`}>
              <BranchFileTree
                cwd={cwd}
                branch={name}
                current={current}
                onOpen={(f) => onView(branchFileView(rowKey, cwd, name, f))}
              />
            </li>
          ),
        ];
      })}
    </ul>
  );
}
