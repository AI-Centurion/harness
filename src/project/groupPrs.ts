import { baseName } from "../util";
import { type Nestable, type Nested, nestPrs } from "./nestPrs";

export type PrGrouping = "files" | "repo" | "branch";
export const PR_GROUPINGS: [PrGrouping, string][] = [["files", "Conflicts"], ["repo", "Repo"], ["branch", "Branch name"]];

// One folder's pull requests nested, then split into chains: a top pull request and those nested under it.
function splitChains<T extends Nestable>(prs: T[]) {
  const chains: Nested<T>[][] = [];
  for (const r of nestPrs(prs, () => true)) {
    if (r.depth === 0) chains.push([r]);
    else chains[chains.length - 1].push(r);
  }
  return chains;
}

// For each chain, whether it changes a file another chain changes.
function findFileSharing<T extends Nestable>(chains: Nested<T>[][]) {
  const paths = chains.map((c) => new Set(c.flatMap((r) => r.pr.files ?? [])));
  const count = new Map<string, number>();
  for (const set of paths) for (const f of set) count.set(f, (count.get(f) ?? 0) + 1);
  return paths.map((set) => [...set].some((f) => count.get(f)! > 1));
}

// One folder's rows for the "files" grouping: the chains that share no file, then those that do.
function groupRepoByFiles<T extends Nestable>(prs: T[], cwd: string, multi: boolean, label: (cwd: string) => string) {
  const chains = splitChains(prs.filter((p) => p.cwd === cwd));
  const sharesFiles = findFileSharing(chains);
  const repo = multi ? label(cwd) : undefined;
  const group = (sharing: boolean, heading: string) => chains.filter((_, i) => sharesFiles[i] === sharing).flatMap((c) => c.map((r) => ({ ...r, heading, repo })));
  return [...group(false, "No shared files"), ...group(true, "Shared files")];
}

type Ordering<T> = { ordered: T[]; headingOf: (p: T) => string | undefined };

// The "repo" grouping: by repo in `cwds` order, under the repo's name when there are several.
function orderByRepo<T extends Nestable>(prs: T[], cwds: string[], multi: boolean, label: (cwd: string) => string): Ordering<T> {
  return {
    ordered: [...prs].sort((a, b) => cwds.indexOf(a.cwd) - cwds.indexOf(b.cwd)),
    headingOf: (p) => (multi ? label(p.cwd) : undefined),
  };
}

// The "branch" grouping: each shared branch's pull requests together under its name, then the rest.
function orderByBranch<T extends Nestable>(prs: T[], sharesBranch: (p: T) => boolean): Ordering<T> {
  const anyShared = prs.some(sharesBranch);
  return {
    ordered: [
      ...prs.flatMap((p, _, all) => {
        if (!sharesBranch(p)) return [];
        const onBranch = all.filter((q) => q.headRefName === p.headRefName);
        return onBranch[0] === p ? onBranch : [];
      }),
      ...prs.filter((p) => !sharesBranch(p)),
    ],
    headingOf: (p) => (sharesBranch(p) ? p.headRefName : anyShared ? "Not grouped" : undefined),
  };
}

// `prs` ordered and nested (`nestPrs`) for the Pull requests list, each row with the heading it sits under and, in
// "files", the repo heading above that; a nested row has its top row's headings. Headings are left out where they
// would tell nothing (one repo, an empty group, no shared branch). "files": by repo in `cwds` order, then the chains
// (a top pull request and those nested under it) that change no file another chain in the repo changes, then the
// rest. "repo": by repo in `cwds` order. "branch": pull requests of different repos on the same branch together under
// its name, the rest after them under "Not grouped".
export function groupPrs<T extends Nestable>(prs: T[], mode: PrGrouping, cwds: string[], label: (cwd: string) => string = baseName): { pr: T; depth: number; heading?: string; repo?: string }[] {
  const multi = cwds.length > 1;
  if (mode === "files") return cwds.flatMap((cwd) => groupRepoByFiles(prs, cwd, multi, label));
  const sharesBranch = (p: T) => mode === "branch" && multi && prs.some((q) => q.cwd !== p.cwd && q.headRefName === p.headRefName);
  const { ordered, headingOf } = mode === "repo" ? orderByRepo(prs, cwds, multi, label) : orderByBranch(prs, sharesBranch);
  // Shared-branch groups keep their place under the branch's name; the others nest under the pull request they go into.
  let top: string | undefined;
  return nestPrs(ordered, (p) => !sharesBranch(p)).map((n) => {
    if (n.depth === 0) top = headingOf(n.pr);
    return { ...n, heading: top };
  });
}
