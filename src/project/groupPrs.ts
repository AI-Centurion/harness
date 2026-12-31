import { baseName } from "../util";
import { type Nestable, nestPrs } from "./nestPrs";
import { type Chain, findOverlaps, type Overlap } from "./overlaps";
import { NEXT_STEPS, type NextStep } from "./prState";

export type PrGrouping = "files" | "repo" | "branch" | "next" | "none";
export const PR_GROUPINGS: [PrGrouping, string][] = [["files", "Conflicts"], ["repo", "Repo"], ["branch", "Branch name"], ["next", "Next step"], ["none", "None"]];

// Where a row says which repository its pull request is in: as its name, under its name, or nowhere, when the heading
// says it or the project has only one.
export type RepoPlace = "name" | "underName" | undefined;
export type GroupedPr<T> = { pr: T; depth: number; heading?: string; repoPlace: RepoPlace; overlap?: Overlap };
type Group<T> = { heading?: string; repoPlace: RepoPlace; overlap?: Overlap; chains: Chain<T>[] };

// `prs` nested (`nestPrs`), then split into chains.
function splitChains<T extends Nestable>(prs: T[]) {
  const chains: Chain<T>[] = [];
  for (const r of nestPrs(prs, () => true)) {
    if (r.depth === 0) chains.push([r]);
    else chains[chains.length - 1].push(r);
  }
  return chains;
}

// The "files" grouping: each set of chains that change the same files, repository by repository, then the rest.
function groupByFiles<T extends Nestable>(prs: T[], cwds: string[], repoPlace: RepoPlace): Group<T>[] {
  const repos = cwds.map((cwd) => findOverlaps(splitChains(prs.filter((p) => p.cwd === cwd))));
  return [
    ...repos.flatMap((r) => r.sets.map((s) => ({ ...s, heading: "Change the same file", repoPlace }))),
    { heading: "No overlap", repoPlace, chains: repos.flatMap((r) => r.alone) },
  ];
}

// The "branch" grouping: each branch that several repositories have a pull request on, whose rows are not nested, then
// the rest, with no heading when there is no such branch.
function groupByBranch<T extends Nestable>(prs: T[], repoPlace: RepoPlace): Group<T>[] {
  const isShared = (p: T) => prs.some((q) => q.cwd !== p.cwd && q.headRefName === p.headRefName);
  const branches = [...new Set(prs.filter(isShared).map((p) => p.headRefName))];
  return [
    ...branches.map((heading): Group<T> => ({ heading, repoPlace: "name", chains: nestPrs(prs.filter((p) => p.headRefName === heading), () => false).map((r) => [r]) })),
    { heading: branches.length ? "In one repository only" : undefined, repoPlace, chains: splitChains(prs.filter((p) => !isShared(p))) },
  ];
}

function groupChains<T extends Nestable>(prs: T[], mode: PrGrouping, cwds: string[], nextStepOf: (p: T) => NextStep, label: (cwd: string) => string): Group<T>[] {
  const repoPlace = cwds.length > 1 ? "underName" : undefined;
  if (mode === "files") return groupByFiles(prs, cwds, repoPlace);
  if (mode === "branch") return groupByBranch(prs, repoPlace);
  if (mode === "repo") return cwds.map((cwd) => ({ heading: label(cwd), repoPlace: undefined, chains: splitChains(prs.filter((p) => p.cwd === cwd)) }));
  const chains = splitChains(prs);
  if (mode === "none") return [{ repoPlace, chains }];
  return NEXT_STEPS.map((step) => ({ heading: step, repoPlace, chains: chains.filter(([top]) => nextStepOf(top.pr) === step) }));
}

// `prs` ordered for the list, each with the heading it sits under, if any. A pull request nested under the one it goes
// into stays there, in the group of the top one. An empty group has no rows, so no heading.
export function groupPrs<T extends Nestable>(prs: T[], mode: PrGrouping, cwds: string[], nextStepOf: (p: T) => NextStep, label: (cwd: string) => string = baseName): GroupedPr<T>[] {
  return groupChains(prs, mode, cwds, nextStepOf, label).flatMap(({ chains, ...group }) => chains.flat().map((r) => ({ ...r, ...group })));
}
