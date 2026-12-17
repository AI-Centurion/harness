import { type PrVisibility } from "../util";
import { type FolderPr } from "./folderPr";
import { formatBranchKey } from "./nestPrs";
import { type FolderRepo } from "./types";

export const isCommentedOn = (commented: Record<string, number[] | string>, p: FolderPr) => {
  const c = commented[p.cwd];
  return Array.isArray(c) && c.includes(p.number);
};

// Whether I am involved in a pull request: author, reviewer, commenter, branch checked out in a linked working tree,
// or Dependabot's when the project's setting is on.
export function makeRelevanceTest(repoList: FolderRepo[], commented: Record<string, number[] | string>, dependabotPrs: (cwd: string) => boolean) {
  const trees = repoList.flatMap((r) => r.worktrees.map((w) => formatBranchKey(r.cwd, w.branch)));
  return (p: FolderPr) =>
    p.involved !== false || (dependabotPrs(p.cwd) && !!p.dependabot) || isCommentedOn(commented, p) || trees.includes(formatBranchKey(p.cwd, p.headRefName));
}

// Per repository's `mode`: none of a "none" repository's pull requests, all of an "all" one's, and of a "relevant" one's
// only those `keep` passes until "Show all" (`all`) appends the others. Each repository shows its own until a repository
// loads (`loaded`). The Branches group still uses the full list.
export function filterPrs(prs: FolderPr[] | undefined, mode: (cwd: string) => PrVisibility, loaded: boolean, keep: (p: FolderPr) => boolean, all: boolean) {
  if (!prs) return prs;
  const listed = prs.filter((p) => mode(p.cwd) !== "none");
  if (!loaded) return listed;
  const shown = listed.filter((p) => mode(p.cwd) === "all" || keep(p));
  return all ? [...shown, ...listed.filter((p) => !shown.includes(p))] : shown;
}
