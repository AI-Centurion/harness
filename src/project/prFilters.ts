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

// With the option on, only pull requests I am involved in, plus the open one, until "Show all" appends the others;
// unfiltered until a repository loads. The Branches group still uses the full list.
export function filterPrs(prs: FolderPr[] | undefined, filtered: boolean, keep: (p: FolderPr) => boolean, all: boolean) {
  const involvedPrs = prs && filtered ? prs.filter(keep) : prs;
  const otherPrs = prs && involvedPrs ? prs.filter((p) => !involvedPrs.includes(p)) : [];
  return all && involvedPrs ? [...involvedPrs, ...otherPrs] : involvedPrs;
}
