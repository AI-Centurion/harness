import { type PrVisibility, type PullRequest } from "../util";
import { type FolderPr } from "./folderPr";
import { formatBranchKey } from "./nestPrs";
import { type FolderRepo } from "./types";

export const isCommentedOn = (commented: Record<string, number[] | string>, p: FolderPr) => {
  const c = commented[p.cwd];
  return Array.isArray(c) && c.includes(p.number);
};

// Whether a pull request concerns me in project `project` by its own fields: a Harness agent of this project opened it
// (`agentProject`), under my login or a bot's; or my login is involved (`involved`) and I reviewed it or was asked to,
// or no agent of another project opened it. A list from before `involved` counts every one.
const isInvolvedIn = (p: PullRequest, project: string) => p.agentProject === project || (p.involved !== false && (!!p.reviewer || !p.agentProject));

// Whether a pull request is relevant in project `project`: involved (`isInvolvedIn`), Dependabot's when the
// repository shows those, commented on, or its branch checked out in a working tree. The list and the count beside
// the project's name both use it.
export function isRelevantPr(p: PullRequest, project: string, { dependabot, commented, checkedOut }: { dependabot: boolean; commented: boolean; checkedOut: boolean }) {
  return isInvolvedIn(p, project) || (dependabot && !!p.dependabot) || commented || checkedOut;
}

// `isRelevantPr` for the pull requests of `repoList`'s repositories, with the ones I commented on (`commented`).
export function makeRelevanceTest(project: string, repoList: FolderRepo[], commented: Record<string, number[] | string>, dependabotPrs: (cwd: string) => boolean) {
  const trees = repoList.flatMap((r) => r.worktrees.map((w) => formatBranchKey(r.cwd, w.branch)));
  return (p: FolderPr) =>
    isRelevantPr(p, project, { dependabot: dependabotPrs(p.cwd), commented: isCommentedOn(commented, p), checkedOut: trees.includes(formatBranchKey(p.cwd, p.headRefName)) });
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
